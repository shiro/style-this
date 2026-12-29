import { DevEnvironment, Environment, EnvironmentModuleNode, Plugin, UserConfig, ViteDevServer } from "vite";
import { existsSync } from "fs";
import { readFile } from "fs/promises";
import { basename, dirname, join, posix, relative, resolve as resolvePath } from "path";
import {
  Transformer,
  initializeStyleThis,
  CssCacheEntry,
  CssSourceMapData,
} from "@style-this/core/compiler";
import { generateCssSourceMap } from "@style-this/core/cssSourceMap";
import { atomicLayerOrder, createCssCacheEntry, isInNodeModules, readSourceFile, wrapAtomicCss } from "@style-this/core/plugin";
import { createRequire } from "node:module";
import { Filter, filterMatches, fromVirtualPath, normalizePath, splitQuery, timeoutPromise, TIMEOUT, toVirtualPath } from "./util";
import { handleTransformError, isPlainCssExtension, transformWarning } from "./util";
import {
  isSvelteFile,
  extractSvelteScript,
  rewrapSvelteScript,
  svelteSources,
  svelteByteOffsetMapper,
  remapSvelteSourcemap,
  type SvelteSources,
} from "./svelte";
import { CacheRegistry } from "./cacheRegistry";

/**
 * Sends a virtual module (css) to the client as an HMR update.
 *
 * Don't use `environment.reloadModule` for this: it marks the module's transitive importers as HMR-updated too (their
 * `?t=` import timestamps change) even though they're never sent to the client. When such an importer is later fetched
 * in a batch update, it imports the source module under a new URL than the one in the update payload, so the source
 * module executes twice and solid-refresh keeps rendering the registry that never receives further updates.
 */
const reloadVirtualModule = (environment: DevEnvironment, mod: EnvironmentModuleNode) => {
  if (environment.config.server.hmr === false) return;
  environment.moduleGraph.invalidateModule(mod);
  const timestamp = Math.max(Date.now(), mod.lastHMRTimestamp + 1);
  mod.lastHMRTimestamp = timestamp;
  environment.hot.send({
    type: "update",
    updates: [
      {
        type: "js-update",
        path: mod.url,
        acceptedPath: mod.url,
        timestamp,
        explicitImportRequired: false,
        isWithinCircularImport: false,
      },
    ],
  });
};

const TIMEOUT_DURATION = 5 * 60 * 1000; // 5 minutes
/** The extensions the compiler parses (oxc's `SourceType::from_path`). */
const transformExtensionRegex = /\.(?:[jt]sx?|[mc][jt]s)$/;
export const DefaultImport = Symbol();

export interface StyleThisViteOptions {
  cssExtension?: string;
  filter?: Filter | Filter[];
  ignoredImports?: Record<string, true | (string | typeof DefaultImport)[]>;
  /** Logs transforms and keeps intermediate programs for inspection. @default false */
  debug?: boolean;
  atomic?: boolean;
  useRequire?: boolean;
  /** @internal */
  cacheRegistry?: CacheRegistry;
}

type ViteConfig = Pick<UserConfig, "ssr">;

export interface ExtraFields {
  cssExtension: string;
  __mocks: Map<string, string>;
  __getDebugVirtualModules: () => Record<string, string>;
}

const vitePlugin = (options: StyleThisViteOptions = {}): Plugin & ExtraFields => {
  const { cssExtension = "css", debug = false, useRequire, cacheRegistry = new CacheRegistry() } = options;
  // atomic mode validates the declarations of a block as CSS, preprocessor syntax breaks that. Such styles are
  // emitted like in default mode, atomic mode is off for the plugin and the compiler
  const atomicUnsupported = !!options.atomic && !isPlainCssExtension(cssExtension);
  const atomic = !!options.atomic && !atomicUnsupported;
  let atomicUnsupportedWarned = false;
  let { filter = [] } = options;

  if (!Array.isArray(filter)) filter = [filter];

  const debugLog = (...args: unknown[]) => {
    if (debug) console.log("[style-this]", ...args);
  };

  // an empty list ignores the whole module
  const ignoredImports: Record<string, string[]> = {};
  for (const [key, value] of Object.entries(options.ignoredImports ?? {})) {
    if (value === true) {
      ignoredImports[key] = [];
    } else if (value.length > 0) {
      ignoredImports[key] = value.map((item) => (item === DefaultImport ? "__global__export__" : item));
    }
  }

  const virtualModulePrefix = "virtual:style-this:";
  const resolvedVirtualModulePrefix = "\0" + virtualModulePrefix;

  // Store source map metadata alongside CSS cache
  const cssSourceMapMetadata = new Map<
    string,
    { sourcemapData: CssSourceMapData; originalSource: string }
  >();

  // Store debug virtual modules
  const debugVirtualModules = new Map<string, string>();

  // the same module can be evaluated multiple times with the same key, keep every evaluation
  const onDebugVirtualModule = (name: string, code: string) => {
    let key = name;
    for (let i = 2; debugVirtualModules.has(key); i++) key = `${name} #${i}`;
    debugVirtualModules.set(key, code);
  };

  /** Files that contain styled templates. */
  const watchedFiles = new Set<string>();
  /** Files whose styles have to be evaluated again in the next build of a watch build. */
  const invalidatedFiles = new Set<string>();
  /** The `watchedFiles` of the latest build of each environment, builds only emit the atomic CSS these use. */
  const buildFiles = new Map<Environment, Set<string>>();
  type Resolve = (id: string, importer: string) => Promise<string | undefined>;
  let createLoadFile: (resolve: Resolve) => (id: string, importer: string) => Promise<[string, string]>;
  let server: ViteDevServer | undefined;
  // the plugin instance can be reused for a build after serving, the build must not take the dev paths
  const devServer = (environment: Environment | undefined) => (environment?.mode === "build" ? undefined : server);
  let styleThis: Transformer;
  let cwd = process.cwd();
  const mocks = new Map<string, string>();
  /** Vite's `import.meta.env` for evaluated code, only known once the config is resolved. */
  let env: Record<string, unknown>;
  /** Files evaluated with `import.meta`, their styles can depend on `env`. */
  const envFiles = new Set<string>();
  let root = cwd;
  let publicDir = "";
  /** Relative to the root like an url in HTML, vite resolves these in CSS, also ones outside of it (`/../a.png`). */
  const resolveCssUrl = (url: string, filepath: string) => {
    const [, file, query] = /^([^?#]*)(.*)$/s.exec(url)!;
    const folder = normalizePath(relative(root, dirname(filepath)));
    // vite decodes urls, a `%` of a folder name has to be encoded
    const encode = (path: string) => path.replaceAll("%", "%25");
    let path = posix.join(encode(folder), file);
    // vite prefers a file of `publicDir` for `/<path>`, not for the same file written as `/../<root>/<path>`
    if (publicDir && existsSync(join(publicDir, posix.join(folder, decodeURI(file))))) {
      path = `../${encode(basename(root))}/${path}`;
    }
    return `/${path}${query}`;
  };

  const toVirtualId = (filepath: string) => resolvedVirtualModulePrefix + toVirtualPath(cwd, filepath);
  const fromVirtualId = (id: string) => fromVirtualPath(cwd, id.slice(resolvedVirtualModulePrefix.length));

  /**
   * The atomic CSS of builds, without the rules of changed styles and removed files of previous builds in watch mode.
   *
   * The dev server keeps these: the atomic CSS and the modules with the new class names are updated separately,
   * elements would lose the styles of their old classes in between.
   */
  const getBuildAtomicCss = () => styleThis.get_atomic_css([...buildFiles.values()].flatMap((files) => [...files]));

  const atomicEntrypointId = resolvedVirtualModulePrefix + "__style_this_atomic_entrypoint.css";
  /**
   * Atomic CSS last served by the entrypoint, per environment and module id.
   *
   * The entrypoint can be loaded under several ids, e.g. SolidStart inlines SSR styles in dev by importing
   * `<id>?inline`. Each variant is a separate module that has to be invalidated on its own.
   */
  const servedAtomicCss = new Map<string, Map<string, string>>();
  let atomicCssUpdateTimer: NodeJS.Timeout | undefined;

  const atomicQueryWarning = (id: string, importer?: string) =>
    `'${id}'${importer ? ` (imported by '${importer}')` : ""} doesn't contain the atomic CSS in builds, ` +
    `import '@style-this/core/atomic' without a query`;

  /** Reloads the atomic entrypoint in every environment that has served outdated atomic CSS. */
  const scheduleAtomicCssUpdate = () => {
    clearTimeout(atomicCssUpdateTimer);
    atomicCssUpdateTimer = setTimeout(() => {
      if (!server) return;
      const atomicCss = styleThis.get_atomic_css();
      for (const environment of Object.values(server.environments)) {
        const served = servedAtomicCss.get(environment.name);
        for (const id of new Set([atomicEntrypointId, ...(served?.keys() ?? [])])) {
          if (served?.get(id) === atomicCss) continue;
          const mod = environment.moduleGraph.getModuleById(id);
          if (!mod) {
            served?.delete(id);
            continue;
          }
          // only the plain CSS module is HMR-accepting in the browser, query variants (`?inline`, ...) are
          // re-fetched on their next import
          if (environment.config.consumer === "client" && id === atomicEntrypointId) reloadVirtualModule(environment, mod);
          else environment.moduleGraph.invalidateModule(mod);
        }
      }
    }, 20);
  };

  /**
   * Updates per timestamp and file, `hotUpdate` is called for each environment but invalidates once,
   * invalidating again would compare the file to itself and miss the affected importers.
   * Environments may handle interleaved updates (or be skipped through `applyToEnvironment`), so
   * entries can't be dropped once consumed, they're dropped once outdated instead.
   */
  const HMR_UPDATE_TTL = 60_000;
  const hmrUpdates = new Map<string, { timestamp: number; files: Promise<string[] | undefined> }>();

  /** Drops the cached styles of `files`, they're evaluated again when transformed next. */
  const dropStyles = (files: string[]) => {
    for (const filepath of files) {
      cacheRegistry.invalidateModule(filepath, cssExtension);
      cssSourceMapMetadata.delete(`${filepath}.${cssExtension}`);
    }
  };

  /** Invalidates the changed file and the importers affected by the change, returns them. */
  const invalidateForHotUpdate = async (file: string, type: string, read: () => string | Promise<string>) => {
    if (!watchedFiles.has(file) && !styleThis.has_importers(file)) return;

    if (type === "delete") watchedFiles.delete(file);
    // unreadable files are invalidated like deleted ones
    let code = type === "delete" ? undefined : await Promise.resolve(read()).catch(() => undefined);
    if (code !== undefined && isSvelteFile(file)) code = extractSvelteScript(code) ?? undefined;
    const importers = styleThis.invalidate_file(file, code) as string[];

    const files = [file, ...importers];
    dropStyles(files);
    return files;
  };

  /** `mapOffset` maps UTF-8 byte offsets in the transformed code to ones in `originalSource`. */
  const createCachePromise = (
    originalSource: string,
    mapOffset: (offset: number) => number = (offset) => offset,
  ): CssCacheEntry =>
    createCssCacheEntry(originalSource, (css, sourcemapData, filepath) => {
      if (!(css instanceof Error) && sourcemapData && filepath) {
        cssSourceMapMetadata.set(filepath, {
          sourcemapData: sourcemapData.map((entry) => ({ ...entry, start: mapOffset(entry.start) })),
          originalSource,
        });
      }
    });

  return {
    name: "vite:style-this",
    enforce: "pre",

    cssExtension,
    __mocks: mocks,
    __getDebugVirtualModules: () => Object.fromEntries(debugVirtualModules),

    configureServer(viteServer) {
      server = viteServer;
    },

    // not `config`, vite 6 calls it without a plugin context
    configResolved(resolvedConfig) {
      // the urls in the CSS of a reused instance are relative to the previous root
      if (root !== resolvedConfig.root) dropStyles([...watchedFiles]);
      root = resolvedConfig.root;
      publicDir = resolvedConfig.publicDir;
      // a reused instance (`server.restart()` on `.env` changes, another `build()`) keeps the evaluated styles
      if (env && JSON.stringify(env) !== JSON.stringify(resolvedConfig.env)) {
        for (const file of envFiles) dropStyles([file, ...(styleThis.invalidate_file(file) as string[])]);
        envFiles.clear();
      }
      env = resolvedConfig.env;
      if (!atomicUnsupported || atomicUnsupportedWarned) return;
      atomicUnsupportedWarned = true;
      resolvedConfig.logger.warn(
        `[style-this] atomic mode doesn't support the '${cssExtension}' cssExtension, styles aren't atomized and are emitted as in default mode`,
      );
    },

    async config(config: ViteConfig) {
      // externalized packages are imported by node directly during SSR, skipping `resolveId`,
      // `@style-this/core/atomic` must be resolved to the virtual atomic CSS module instead
      const noExternal = config.ssr?.noExternal;
      if (noExternal !== true) {
        config.ssr = {
          ...(config.ssr ?? {}),
          noExternal: [
            ...(noExternal == undefined ? [] : Array.isArray(noExternal) ? noExternal : [noExternal]),
            "@style-this/core",
          ],
        };
      }

      // a plugin instance can be configured several times (e.g. reused for another build), a new transformer
      // would lose the evaluation state (atomic CSS, dependencies) of the CSS that's cached already
      if (styleThis) return;

      await initializeStyleThis();

      cwd = process.cwd();
      const require = createRequire(cwd + "/package.json");

      // like Node from the importer, monorepo packages can have their own dependencies, then from the project
      // for files outside of it
      const nodeResolve = (id: string, importer: string) =>
        normalizePath(require.resolve(id, { paths: [dirname(importer), cwd] }));

      createLoadFile = (resolve: Resolve) => async (
        id: string,
        importer: string,
      ): Promise<[string, string]> => {
        if (mocks.has(id)) return [nodeResolve(id, importer), mocks.get(id)!];

        const filepathWithQuery = await resolve(id, importer);

        if (filepathWithQuery == undefined)
          throw new Error(`vite failed to resolve import '${id}'`);

        const [filepath, rawQuery] = splitQuery(filepathWithQuery);
        // `?v=` of optimized deps in dev only busts the browser cache, it's the same module
        const query = rawQuery?.split("&").filter((param) => !param.startsWith("v=")).join("&") || undefined;

        if (filepath.startsWith(resolvedVirtualModulePrefix)) {
          const virtualPath = fromVirtualId(filepath);
          const entry = cacheRegistry.getCssModule(virtualPath);
          if (entry && entry !== undefined) {
            const content = await entry;
            return [virtualPath, typeof content === 'string' ? content : ''];
          }
          return [virtualPath, ''];
        }

        // modules with a query (e.g. `?raw`) are generated from the file by the compiler
        if (query !== undefined) return [`${filepath}?${query}`, await readFile(filepath, "utf-8")];

        const source = await readSourceFile(id, filepath);
        if (source !== undefined) return [filepath, source];

        return [nodeResolve(id, importer), ""];
      };

      styleThis = new Transformer({
        cwd,
        ignoredImports,
        loadFile: createLoadFile(async () => {
          throw new Error("transform must be called with a plugin context loadFile");
        }),
        cacheRegistry,
        cssExtension,
        useRequire,
        importMeta: (filepath) => {
          envFiles.add(filepath);
          // a copy, evaluated code mustn't change vite's config
          return { env: { ...env } };
        },
        resolveCssUrl,
        debug,
        atomic,
        onDebugVirtualModule,
      });
    },

    resolveId(id, importer) {
      if (id === '@style-this/core/atomic') return atomicEntrypointId;

      if (atomic && id.startsWith('@style-this/core/atomic?') && !devServer(this.environment)) {
        this.warn(atomicQueryWarning(id, importer));
      }

      if (id.startsWith(virtualModulePrefix)) {
        if (!importer)
          throw new Error(`Virtual module '${id}' must be imported from another module, not loaded directly`);

        const idPart = id.slice(virtualModulePrefix.length);

        return toVirtualId(resolvePath(dirname(importer), idPart));
      }

      if (importer && importer.startsWith(resolvedVirtualModulePrefix) && importer.endsWith('.style-this.js')) {
        const virtualPath = fromVirtualId(importer);
        const sourceFilePath = virtualPath.slice(0, -'.style-this.js'.length);

        if ((id.startsWith('./') || id.startsWith('../')) && sourceFilePath) {
          return normalizePath(resolvePath(dirname(sourceFilePath), id));
        }
      }
    },

    async load(fullId) {
      if (!fullId.startsWith(resolvedVirtualModulePrefix)) return;

      const [id] = splitQuery(fullId);
      const server = devServer(this.environment);

      if (id === atomicEntrypointId) {
        if (atomic) {
          // the atomic CSS is only complete once all modules are transformed, it's set in `renderChunk`
          if (!server) {
            // other plugins can resolve to `<id>?inline`
            if (fullId !== atomicEntrypointId) this.warn(atomicQueryWarning(fullId.replace(id, '@style-this/core/atomic')));
            return { code: atomicLayerOrder };
          }

          // wait for pending atomic modules, ones that aren't transformed yet trigger a reload once
          // they resolve (see `scheduleAtomicCssUpdate`)
          await Promise.all(
            Array.from(watchedFiles, (file) => cacheRegistry.getAtomicModule(`${file}.style-this.js`)),
          );

          const atomicCss = styleThis.get_atomic_css();

          if (typeof atomicCss !== "string") {
            throw new Error(`Unexpected atomic CSS type: ${typeof atomicCss}`);
          }

          const environmentName = this.environment?.name ?? "client";
          let served = servedAtomicCss.get(environmentName);
          if (!served) servedAtomicCss.set(environmentName, (served = new Map()));
          served.set(fullId, atomicCss);

          return {
            code: wrapAtomicCss(atomicCss),
          };
        } else {
          return {
            code: '/* @style-this/core/atomic is a no-op in non-atomic mode */',
          };
        }
      }

      const filepath = fromVirtualId(id);
      const isAtomicProgram = filepath.endsWith('.style-this.js');

      // cache keys are the source file path with the virtual module's suffix
      const entry = isAtomicProgram ? cacheRegistry.getAtomicModule(filepath) : cacheRegistry.getCssModule(filepath);
      if (entry == undefined) {
        throw new Error(
          `failed to load virtual file '${filepath}' from id '${id}'`,
        );
      }

      const sourceFilepath = filepath.slice(0, -(isAtomicProgram ? '.style-this.js' : `.${cssExtension}`).length);
      // in dev, HMR is handled by `hotUpdate`, watching here would reload the virtual module
      // before its source file is re-transformed
      if (!server) this.addWatchFile(sourceFilepath);

      const resolved = await timeoutPromise(entry, TIMEOUT_DURATION).catch((error) => {
        if (error == TIMEOUT) {
          throw new Error(`CSS entry '${filepath}' did not resolve within ${TIMEOUT_DURATION / 1000 / 60} minutes (timeout)`);
        }
        throw error;
      });

      // their imports can be compiled away, watch builds only know the files they load otherwise
      if (!server) {
        for (const dependency of styleThis.get_evaluated_dependencies(sourceFilepath) as string[]) {
          this.addWatchFile(dependency);
        }
      }

      if (resolved instanceof Error)
        handleTransformError(sourceFilepath, entry.code, resolved);

      // Ensure resolved is a string
      if (typeof resolved !== "string") {
        throw new Error(`Unexpected CSS resolution type: ${typeof resolved}`);
      }

      const metadata = isAtomicProgram ? undefined : cssSourceMapMetadata.get(filepath);
      if (metadata) {
        return {
          code: resolved,
          map: generateCssSourceMap(
            resolved,
            metadata.sourcemapData,
            sourceFilepath,
            metadata.originalSource,
            filepath,
          ),
        };
      }

      return {
        code: resolved,
      };
    },

    buildEnd(error) {
      if (!atomic || error || devServer(this.environment)) return;
      // files that aren't imported anymore aren't part of the build, unchanged ones weren't transformed again
      buildFiles.set(this.environment, new Set([...this.getModuleIds()].filter((id) => watchedFiles.has(id))));
      if (this.getModuleInfo(atomicEntrypointId)) return;
      if (getBuildAtomicCss()) {
        this.warn(`atomic CSS is dropped, '@style-this/core/atomic' isn't imported`);
      }
    },

    /**
     * Sets the atomic CSS of the entrypoint before vite's CSS plugin collects the chunk's stylesheet (this plugin's
     * hooks run first). It goes through vite's CSS transforms like in dev, so it's processed by the user's PostCSS
     * config, minified and hashed like any other CSS.
     */
    async renderChunk(_code, chunk) {
      if (!atomic || devServer(this.environment) || !(atomicEntrypointId in chunk.modules)) return null;

      const transformCss = async (pluginName: string, css: string) => {
        const transform = this.environment.plugins.find((plugin) => plugin.name === pluginName)?.transform;
        const handler = typeof transform === "function" ? transform : transform?.handler;
        if (!handler) this.error(`vite's '${pluginName}' plugin wasn't found, the atomic CSS can't be emitted`);
        const result = await handler.call(this as ThisParameterType<typeof handler>, css, atomicEntrypointId);
        return (typeof result === "string" ? result : result?.code) ?? css;
      };

      // `vite:css-post` records the build CSS in its `transform`
      await transformCss("vite:css-post", await transformCss("vite:css", wrapAtomicCss(getBuildAtomicCss())));
      return null;
    },

    closeBundle() {
      if (devServer(this.environment)) clearTimeout(atomicCssUpdateTimer);
    },

    /** Watch builds (`vite build --watch`), the dev server's updates are handled by `hotUpdate`. */
    async watchChange(id, { event }) {
      if (devServer(this.environment)) return;
      const file = normalizePath(id);
      const files = await invalidateForHotUpdate(file, event, () => readFile(file, "utf-8"));
      for (const invalidated of files ?? []) invalidatedFiles.add(invalidated);
    },

    /** Files with invalidated styles are unchanged themselves if only a dependency of theirs changed. */
    shouldTransformCachedModule({ id }) {
      return invalidatedFiles.delete(id);
    },

    async hotUpdate({ file, type, timestamp, modules, read }) {
      const key = `${timestamp}:${file}`;
      let update = hmrUpdates.get(key);
      if (!update) {
        // entries are inserted in about timestamp order, outdated ones left behind are dropped later
        for (const [outdatedKey, outdated] of hmrUpdates) {
          if (outdated.timestamp >= timestamp - HMR_UPDATE_TTL) break;
          hmrUpdates.delete(outdatedKey);
        }
        update = { timestamp, files: invalidateForHotUpdate(file, type, read) };
        hmrUpdates.set(key, update);
      }
      const files = await update.files;
      if (!files) return;

      const { moduleGraph } = this.environment;
      const result = new Set(modules);

      for (const filepath of files) {
        for (const mod of moduleGraph.getModulesByFile(filepath) ?? []) result.add(mod);

        // CSS modules are self-accepting and would be requested before the re-transform, they
        // get reloaded from `transform` once ready instead
        const cssModule = moduleGraph.getModuleById(toVirtualId(`${filepath}.${cssExtension}`));
        if (cssModule) moduleGraph.invalidateModule(cssModule);

        const atomicModule = moduleGraph.getModuleById(toVirtualId(`${filepath}.style-this.js`));
        if (atomicModule) result.add(atomicModule);
      }

      return [...result];
    },

    transform: {
      // before the transforms of other `enforce: "pre"` plugins wherever it's listed, framework compilers
      // (e.g. Svelte's) output code the styles can't be extracted from
      order: "pre",
      async handler(code, filepath) {
        if (
          !filepath ||
          filepath.startsWith("\0") ||
          isInNodeModules(filepath) ||
          filepath.includes("?") ||
          filepath.endsWith(".style-this.js") ||
          (!transformExtensionRegex.test(filepath) && !isSvelteFile(filepath))
        ) {
          return;
        }

        if (!filterMatches(filter, filepath)) {
          return;
        }

        // edited files are transformed without `shouldTransformCachedModule` being asked. Other environments don't
        // need the entry, they transform edited files as well and share the evaluated styles
        invalidatedFiles.delete(filepath);

        let codeToTransform = code;
        let svelte: SvelteSources | undefined;
        let mapOffset: ((offset: number) => number) | undefined;

        if (isSvelteFile(filepath)) {
          svelte = svelteSources(code) ?? undefined;
          // without a script it's only transformed (as empty) if it was before, which drops its imports
          if (!svelte && !watchedFiles.has(filepath)) return;
          codeToTransform = svelte?.program ?? "";
          mapOffset = svelte && svelteByteOffsetMapper(svelte);
        }

        const cssFilepath = `${filepath}.${cssExtension}`;
        const atomicProgramFilepath = `${filepath}.style-this.js`;

        const skipCssEval = cacheRegistry.hasCssModule(cssFilepath) && (!atomic || cacheRegistry.hasAtomicModule(atomicProgramFilepath));

        try {
          const startTime = performance.now();

          if (atomic && !cacheRegistry.hasAtomicModule(atomicProgramFilepath)) {
            cacheRegistry.setAtomicModule(atomicProgramFilepath, createCachePromise(code, mapOffset));
          }

          if (!cacheRegistry.hasCssModule(cssFilepath)) {
            cacheRegistry.setCssModule(cssFilepath, createCachePromise(code, mapOffset));
          }

          const transformedResult = await styleThis.transform(
            codeToTransform,
            filepath,
            skipCssEval,
            // resolve within this transform's own environment/context, other contexts may resolve
            // differently or be disposed already
            createLoadFile(async (id, importer) => id ? (await this.resolve(id, importer))?.id : undefined),
            (warning) => this.warn(transformWarning(filepath, code, warning)),
          );
          if (!transformedResult) {
            watchedFiles.delete(filepath);
            // the compiler resolves these as empty, they would be taken as cached CSS once the file gains styles
            cacheRegistry.invalidateModule(filepath, cssExtension);
            return;
          }
          debugLog(`transformed ${filepath} in ${(performance.now() - startTime).toFixed(1)}ms`);
          watchedFiles.add(filepath);

          const server = devServer(this.environment);
          if (atomic && !server) {
            // other environments can render before this one's `buildEnd`
            const files = buildFiles.get(this.environment);
            if (files) files.add(filepath);
            else buildFiles.set(this.environment, new Set([filepath]));
          }

          if (server && !skipCssEval) {
            for (const environment of Object.values(server.environments)) {
              if (environment.config.consumer !== "client") continue;
              const cssModule = environment.moduleGraph.getModuleById(toVirtualId(cssFilepath));
              if (cssModule?.importers.size) reloadVirtualModule(environment, cssModule);
            }

            if (atomic) cacheRegistry.getAtomicModule(atomicProgramFilepath)?.then(scheduleAtomicCssUpdate);
          }

          if (svelte) {
            const rewrapped = rewrapSvelteScript(code, transformedResult.code);
            return { code: rewrapped.file, map: remapSvelteSourcemap(transformedResult.sourcemap, svelte, rewrapped) };
          }

          return {
            code: transformedResult.code,
            map: transformedResult.sourcemap,
          };
        } catch (err) {
          watchedFiles.add(filepath);
          handleTransformError(filepath, code, err);
        }
      },
    },
  };
};

export default vitePlugin;
