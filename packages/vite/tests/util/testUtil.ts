import { beforeEach, vi, type Mock } from "vitest";
import { afterEach } from "vitest";
import type { ConfigPluginContext, Plugin, Rollup, UserConfig } from "vite";
import remapping from "@jridgewell/remapping";
import type { generateCssSourceMap } from "@style-this/core/cssSourceMap";
import vitePlugin from "../../src/index";
import { existsSync } from "fs";
import { readFile, rm, stat } from "fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "path";
import { expect } from "vitest";

export const MONOREPO_ROOT_DIR = resolve(join(__dirname, "../../../.."));

const normalizeTemporaryProgramKeys = (entries: [string, string][]): [string, string][] => {
  return entries.map(([key, value]) => {
    // Normalize the key by sorting variables within the braces
    // Key format: "path: {var1, var2, ...}"
    const match = key.match(/^(.*?):\s*\{([^}]*)\}(.*)$/);
    if (match) {
      const [, path, varsStr, rest] = match;
      const vars = varsStr.split(',').map(v => v.trim()).sort().join(', ');
      const normalizedKey = `${path}: {${vars}}${rest}`;
      return [normalizedKey, value];
    }
    return [key, value];
  });
};

const handleAtomicProgram = async (
  testDir: string,
  entry: string,
  plugin: Awaited<ReturnType<typeof setupPlugin>>,
  outDir: string,
) => {
  const entryPath = `${testDir}/${entry}`;
  const atomicProgramId = plugin.resolveId(`virtual:style-this:${entryPath}.style-this.js`, entryPath);
  if (!atomicProgramId) throw new Error(`Failed to resolve atomic program for entry: ${entry}`);

  const atomicProgram = await plugin.load(atomicProgramId);
  if (typeof atomicProgram !== "object") throw new Error("expected object");

  await expect(atomicProgram.code).toMatchFileSnapshot(`${outDir}/${entry}.compile.style-this.js`);
};

const snapshotAtomicEntrypoint = async (
  outDir: string,
  atomicCss: string,
) => {
  await expect(atomicCss).toMatchFileSnapshot(
    `${outDir}/atomic.entrypoint.css`,
  );
};

// relative imports are resolved from the filesystem, the resolver only maps bare specifiers and overrides
export const getResolver = async (): Promise<Record<string, string>> => ({
  "@style-this/core": "",
  "@style-this/solid": "",
});

// vite's default `resolve.extensions`, tried after the exact path
const resolveExtensions = ["", ".mjs", ".js", ".mts", ".ts", ".jsx", ".tsx", ".json"];

const resolveFile = async (id: string) => {
  const queryIndex = id.indexOf("?");
  const [filepath, query] = queryIndex === -1 ? [id, ""] : [id.slice(0, queryIndex), id.slice(queryIndex)];
  for (const extension of resolveExtensions) {
    const stats = await stat(filepath + extension).catch(() => undefined);
    if (stats?.isFile()) return filepath + extension + query;
  }
};

export const evaluateProgramWithMode = async (
  testDir: string,
  entry: string,
  plugin: Awaited<ReturnType<typeof setupPlugin>>,
  mode: "atomic" | "default",
) => {
  const outDir = `${testDir}/out/${mode}`;
  const entryFilepath = `${testDir}/${entry}`;
  const code = await readFile(entryFilepath, "utf-8");
  const transformResult = await plugin.transform(code, entryFilepath);

  if (transformResult) {
    transformResult.code = transformResult.code.replaceAll(testDir, "");
  }

  await expect(transformResult?.code).toMatchFileSnapshot(
    `${outDir}/${entry}`,
  );

  if (mode === 'atomic') {
    await handleAtomicProgram(testDir, entry, plugin, outDir);
  }

  const cssImport = `virtual:style-this:${entryFilepath}.${plugin.cssExtension}`;
  const cssId = plugin.resolveId(cssImport, entryFilepath);
  if (!cssId) throw new Error(`Failed to resolve id for '${cssImport}'`);

  const cssRaw = await plugin.load(cssId);
  if (!cssRaw || typeof cssRaw !== "object") throw new Error(`Expected CSS module object for '${cssImport}'`);
  const { code: cssCode, map } = cssRaw;

  await expect(cssCode).toMatchFileSnapshot(
    `${outDir}/${entry}.${plugin.cssExtension}`,
  );

  // Save as .sourcemap.{ext} file (using entry's extension)
  const sourceMapPath = `${outDir}/${entry}.sourcemap.${entry.split('.').pop()}`;

  // files without any CSS have no source map, every other CSS module must have one
  if (cssCode === "") {
    expect(map, `source map of empty CSS module '${cssImport}'`).toBeUndefined();
    // vitest doesn't track file snapshots that are no longer written, remove the stale one when updating
    if (existsSync(sourceMapPath)) {
      if (expect.getState().snapshotState.snapshotUpdateState !== "all") {
        expect.fail(`stale snapshot '${sourceMapPath}' of empty CSS module, run with '-u' to remove it`);
      }
      await rm(sourceMapPath);
    }
  } else {
    expect(map, `source map of '${cssImport}'`).toBeTruthy();
    const sourceContent = map!.sourcesContent?.[0];
    expect(sourceContent, `source map content of '${cssImport}'`).toBeTypeOf("string");

    // Embed sourcemap as JSON comments at the top of the source file
    const sourceMapComment = JSON.stringify(map, null, 2)
      .replaceAll(MONOREPO_ROOT_DIR, "")
      .split('\n')
      .map(line => `// ${line}`)
      .join('\n');

    await expect(`${sourceMapComment}\n\n${sourceContent}`).toMatchFileSnapshot(sourceMapPath);
  }

  const temporaryPrograms = normalizeTemporaryProgramKeys(Object.entries(plugin.__getDebugVirtualModules()))
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, value]) => `// ${key}\n${value}`)
    .join("\n\n")
    .replaceAll(MONOREPO_ROOT_DIR, "");

  await expect(temporaryPrograms).toMatchFileSnapshot(
    `${outDir}/compile_${entry}.js`,
  );
};

export const evaluateProgramBothModes = async (
  testDir: string,
  entry: string,
  resolver: Record<string, string>,
  options?: Record<string, unknown>,
) => {
  // Test with default mode
  resetRandom();
  const defaultPlugin = await setupPlugin(resolver, { ...options, atomic: false });
  await evaluateProgramWithMode(testDir, entry, defaultPlugin, "default");

  // Test with atomic mode
  resetRandom();
  const atomicPlugin = await setupPlugin(resolver, { ...options, atomic: true });
  await evaluateProgramWithMode(testDir, entry, atomicPlugin, "atomic");

  // For single-file test, snapshot atomic entrypoint after transformation
  const outDir = `${testDir}/out/atomic`;
  await handleAtomicProgram(testDir, entry, atomicPlugin, outDir);
  const atomicCss = await atomicPlugin.renderAtomicCss();
  await snapshotAtomicEntrypoint(outDir, atomicCss);
};

export const evaluateProgramBothModesMultiFile = async (
  testDir: string,
  entries: string[],
  resolver: Record<string, string>,
) => {
  // Test with default mode
  resetRandom();
  const defaultPlugin = await setupPlugin(resolver, { atomic: false });
  for (const entry of entries) {
    await evaluateProgramWithMode(testDir, entry, defaultPlugin, "default");
  }

  // Test with atomic mode
  resetRandom();
  const atomicPlugin = await setupPlugin(resolver, { atomic: true });
  
  // Transform all entries first to accumulate atomic CSS
  for (const entry of entries) {
    await evaluateProgramWithMode(testDir, entry, atomicPlugin, "atomic");
  }

  // After all entries processed, snapshot the atomic program exports and entrypoint CSS
  const outDir = `${testDir}/out/atomic`;
  for (const entry of entries) {
    await handleAtomicProgram(testDir, entry, atomicPlugin, outDir);
  }

  // Only snapshot the final atomic entrypoint CSS once at the end
  const atomicCss = await atomicPlugin.renderAtomicCss();
  await snapshotAtomicEntrypoint(outDir, atomicCss);
};

const originalRandom = Math.random;

beforeEach(() => {
  resetRandom();
});

afterEach(() => {
  Math.random = originalRandom;
});

export const resetRandom = (() => {
  let idx = 0;
  return () => {
    idx = 0;
    const mock = vi.fn(() => (++idx % 100) * 0.01);
    Math.random = mock;
  };
})();

export const tsx = (raw: TemplateStringsArray) => raw.join("");

export const VIRTUAL_PREFIX = "\0virtual:style-this:";
export const ATOMIC_ENTRYPOINT_ID = `${VIRTUAL_PREFIX}__style_this_atomic_entrypoint.css`;

export type TestPlugin = Awaited<ReturnType<typeof setupPlugin>>;

/** The code of a module the plugin loads, "" if it has none. */
export const loadCode = async (plugin: TestPlugin, id: string) => {
  const result = await plugin.load(id);
  return result?.code ?? "";
};

/**
 * Rejects if `promise` doesn't settle within `ms`, so hangs (e.g. deadlocks, the plugin's own timeouts are minutes)
 * fail with `label` instead of the test timeout.
 */
export const failIfHangs = <T,>(promise: Promise<T>, label: string, ms = 5000) => {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  return Promise.race([
    promise,
    new Promise<never>((_, reject) => {
      timeout = setTimeout(() => reject(new Error(`${label} never settled`)), ms);
    }),
  ]).finally(() => clearTimeout(timeout));
};

/** The id of the virtual module `<file>.<ext>`, relative to the cwd `setupPlugin` pins, like vite's for sources in it. */
export const virtualId = (file: string, ext: string) => `${VIRTUAL_PREFIX}${relative(MONOREPO_ROOT_DIR, file)}.${ext}`;

export type FakeModule = { id: string; url: string; file: string; lastHMRTimestamp: number; importers: Set<FakeModule> };

const createModule = (id: string, importers: FakeModule[] = []): FakeModule => ({
  id,
  url: `/@id/__x00__${id.slice(1)}`,
  file: id,
  lastHMRTimestamp: 0,
  importers: new Set(importers),
});

/** A dev server environment, only the parts the plugin uses. */
export const createEnvironment = (name = "client", consumer: "client" | "server" = "client") => {
  const modules = new Map<string, FakeModule>();
  return {
    name,
    config: { consumer, server: { hmr: {} } },
    reloadModule: vi.fn(),
    hot: { send: vi.fn() },
    moduleGraph: {
      getModuleById: (id: string) => modules.get(id),
      getModulesByFile: (file: string) => new Set([...modules.values()].filter((mod) => mod.file === file)),
      invalidateModule: vi.fn(),
    },
    /** Adds a source file with its virtual modules, the way vite would after loading it. */
    addSourceFile(file: string, atomic: boolean) {
      const source = createModule(file);
      modules.set(file, source);
      for (const ext of atomic ? ["css", "style-this.js"] : ["css"]) {
        const id = virtualId(file, ext);
        modules.set(id, createModule(id, [source]));
      }
      return source;
    },
    addModule(id: string) {
      const mod = createModule(id);
      modules.set(id, mod);
      return mod;
    },
  };
};

export type Environment = ReturnType<typeof createEnvironment>;

/**
 * CSS that applies to a file. In atomic mode that's its module CSS plus only the atomic entrypoint rules of the
 * classes its atomic module (`<file>.style-this.js`) currently references, other files' (and stale) atomic rules
 * are excluded.
 */
export const cssOfFile = async (
  load: (id: string) => Promise<string>,
  file: string,
  options: { atomic: boolean },
) => {
  const moduleCss = await load(`${VIRTUAL_PREFIX}${file}.css`);
  if (!options.atomic) return moduleCss;

  const atomicModule = await load(`${VIRTUAL_PREFIX}${file}.style-this.js`);
  const classes = new Set(
    [...atomicModule.matchAll(/=\s*"([^"]*)"/g)].flatMap(([, value]) => value.split(/\s+/).filter(Boolean)),
  );
  const entrypoint = await load(ATOMIC_ENTRYPOINT_ID);
  const rules = [...entrypoint.matchAll(/^\s*\.([\w-]+)[^{]*\{[^}]*\}/gm)]
    .filter(([, name]) => classes.has(name))
    .map(([rule]) => rule.trim());
  return [moduleCss, ...rules].join("\n");
};

/** The function of a plugin hook, which may be an object with a handler. */
export const hookHandler = <F extends (...args: never[]) => unknown>(hook: Rollup.ObjectHook<F, object> | undefined) => {
  if (!hook) throw new Error("the plugin has no such hook");
  return typeof hook === "function" ? hook : hook.handler;
};

/** Runs the `config` hook of `plugin` in `ctx`, the plugin doesn't use the config env. */
export const runConfigHook = (plugin: Plugin, config: UserConfig, ctx = {} as ConfigPluginContext) =>
  hookHandler(plugin.config).call(ctx, config, { command: "serve", mode: "development" });

/** The decoded mappings `remapping` returns with `decodedMappings: true`, its return type isn't narrowed by it. */
export const remapDecoded = (map: Parameters<typeof remapping>[0]) => {
  const { mappings } = remapping(map, () => null, { decodedMappings: true });
  if (typeof mappings === "string") throw new Error("expected decoded mappings");
  return mappings;
};

export const setupPlugin = async (
  resolver: Record<string, string | Promise<string>>,
  options?: Record<string, unknown>,
) => {
  // class name hashes depend on paths relative to cwd, pin it so output doesn't depend on where tests run from
  const cwdSpy = vi.spyOn(process, "cwd").mockReturnValue(MONOREPO_ROOT_DIR);
  const pluginOptions = { debug: true, ...(options || {}) };
  const plugin = vitePlugin(pluginOptions as Parameters<typeof vitePlugin>[0]);

  const ctx = {
    async resolve(id: string, importer?: string) {
      // First try plugin's resolveId for virtual modules
      if (id.startsWith('virtual:style-this:')) {
        const resolved = resolveId(id, '');
        if (resolved) {
          return Promise.resolve({
            id: resolved,
            external: false,
            resolvedBy: "",
          });
        }
      }

      // like vite, relative imports resolve against the importer, the test resolver can override the resolved
      // path (without extension), resolutions can be delayed by passing a promise
      const key = importer && /^\.\.?\//.test(id) ? resolve(dirname(importer), id) : id;
      const resolved = await (Object.hasOwn(resolver, key)
        ? resolver[key]
        : isAbsolute(key) ? resolveFile(key) : undefined);
      if (resolved == undefined) return undefined;
      return Promise.resolve({
        id: resolved,
        external: false,
        resolvedBy: "",
      });
    },
    addWatchFile: vi.fn(),
    warn: vi.fn(),
  } as unknown as Rollup.TransformPluginContext & ConfigPluginContext;

  // the hooks of this plugin return narrower types than vite's plugin types
  const resolveId = hookHandler(plugin.resolveId).bind(ctx) as (id: string, importer?: string) => string | undefined;
  const load = hookHandler(plugin.load).bind(ctx) as (
    id: string,
  ) => Promise<{ code: string; map?: ReturnType<typeof generateCssSourceMap> } | undefined>;
  const transform = hookHandler(plugin.transform).bind(ctx) as (
    code: string,
    id: string,
  ) => Promise<{ code: string; map: string } | undefined>;
  const config = (userConfig: UserConfig) => runConfigHook(plugin, userConfig, ctx);
  // tests call the hooks with fake environments and servers, only the parts the plugin uses
  const hotUpdate = hookHandler(plugin.hotUpdate) as unknown as (
    this: { environment: unknown },
    options: { file: string; type: string; timestamp: number; modules: unknown[]; read: () => string | Promise<string> },
  ) => Promise<{ id: string }[] | undefined>;
  const configureServer = hookHandler(plugin.configureServer) as unknown as (server: {
    environments: Record<string, unknown>;
  }) => void;
  const renderChunk = hookHandler(plugin.renderChunk) as unknown as (
    this: unknown,
    code: string,
    chunk: unknown,
  ) => Promise<unknown>;
  const logger = { warn: vi.fn() };
  try {
    await config({});
    hookHandler(plugin.configResolved)?.call(ctx, { logger, env: { DEV: true } } as never);
  } finally {
    cwdSpy.mockRestore();
  }

  return {
    cssExtension: plugin.cssExtension,
    /** `this.warn` of the hooks */
    warn: ctx.warn as Mock<Rollup.TransformPluginContext["warn"]>,
    /** `logger.warn` of the resolved config */
    logWarn: logger.warn,
    config,
    transform,
    resolveId,
    load,
    __getDebugVirtualModules: plugin.__getDebugVirtualModules.bind(ctx),
    /** Renders a build chunk containing the atomic entrypoint, returns the CSS it passes to vite's CSS plugin. */
    renderAtomicCss: async () => {
      let css: string | undefined;
      const cssPlugin = { name: "vite:css", transform: { handler: (code: string) => ({ code }) } };
      const cssPostPlugin = { name: "vite:css-post", transform: { handler: (code: string) => void (css = code) } };
      await renderChunk.call(
        { ...ctx, environment: { mode: "build", plugins: [cssPlugin, cssPostPlugin] } },
        "",
        { modules: { "\0virtual:style-this:__style_this_atomic_entrypoint.css": {} } },
      );
      if (css === undefined) throw new Error("no atomic CSS was rendered");
      return css;
    },
    hotUpdate,
    configureServer,
  };
};
