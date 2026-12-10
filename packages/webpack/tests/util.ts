import path from "path";
import { mkdtempSync, rmSync } from "fs";
import { tmpdir } from "os";
import { createRequire } from "node:module";
import webpack from "webpack";
import { beforeEach, onTestFinished } from "vitest";
import { webpackLoaderConfig, type LoaderOptions } from "../src/loaders/consts";
import { getState } from "../src/loaders/transform";

type LoaderResult = { err: Error | null | undefined; result?: string; map?: unknown };
type ResolveCallback = (err: Error | null, result?: string) => void;

export const resolveRequest = (context: string, request: string, cb: ResolveCallback) => {
  try {
    const [file, query] = request.split("?", 2);
    const resolved = createRequire(path.join(context, "noop.js")).resolve(file);
    cb(null, query === undefined ? resolved : `${resolved}?${query}`);
  } catch (err) {
    cb(err as Error);
  }
};

let webpackResolver: ReturnType<webpack.Compiler["resolverFactory"]["get"]> | undefined;

/**
 * A loader context `getResolve` with webpack's resolver, configured like a TS project. The resolve options passed
 * to `getResolve` (e.g. `fullySpecified`) are ignored.
 */
export const webpackGetResolve = () => (context: string, request: string, cb: ResolveCallback) => {
  webpackResolver ??= webpack({})!.resolverFactory.get("normal", {
    extensions: [".tsx", ".ts", ".jsx", ".js", ".json"],
    conditionNames: ["import", "module", "default"],
  });
  webpackResolver.resolve({}, context, request, {}, (err, result) => cb(err ?? null, result || undefined));
};

/** Rejects if `promise` doesn't settle within `ms`, so hangs fail with `label` instead of the test timeout. */
export const failIfHangs = <T>(promise: Promise<T>, label: string, ms = 5000) => {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  return Promise.race([
    promise,
    new Promise<never>((_, reject) => {
      timeout = setTimeout(() => reject(new Error(`${label} never settled`)), ms);
    }),
  ]).finally(() => clearTimeout(timeout));
};

/** The transformer and virtual modules the loaders with `options` share. */
export const loaderState = (options: LoaderOptions = {}) => getState(webpackLoaderConfig(options));

// the loader state is per process (and config), tests don't see the virtual modules of earlier ones
const usedOptions = new Map<string, LoaderOptions>();
beforeEach(() => {
  for (const options of usedOptions.values()) {
    loaderState(options).cssFiles.clear();
    loaderState(options).atomicFiles.clear();
  }
});

/** A temporary directory, removed after the test. */
export const tempDir = () => {
  const dir = mkdtempSync(path.join(tmpdir(), "style-this-webpack-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
};

/** Any webpack loader, its loader context is built by `runLoader`. */
export type Loader = (this: never, source: never, inputSourceMap: never) => unknown;

/** `ctx` overrides fields of the loader context. */
export const runLoader = (
  loader: Loader,
  code: string,
  resource: string,
  options: LoaderOptions = {},
  ctx: {
    addDependency?: (file: string) => void;
    getResolve?: (options: { fullySpecified?: boolean }) => typeof resolveRequest;
    emitWarning?: (warning: Error) => void;
  } = {},
  inputSourceMap?: unknown,
) =>
  new Promise<LoaderResult>((resolve) => {
    usedOptions.set(JSON.stringify(options), options);
    const callback = (err: Error | null | undefined, result?: string | Buffer, map?: unknown) =>
      resolve({ err, result: result?.toString(), map });
    const queryStart = resource.indexOf("?");
    loader.call(
      {
        resourcePath: queryStart === -1 ? resource : resource.slice(0, queryStart),
        resourceQuery: queryStart === -1 ? "" : resource.slice(queryStart),
        async: () => callback,
        getOptions: () => options,
        callback,
        addDependency: () => {},
        getResolve: () => resolveRequest,
        emitWarning: () => {},
        ...ctx,
      } as never,
      Buffer.from(code) as never,
      inputSourceMap as never,
    );
  });

/** The virtual module import the transform inserted into `filepath`, as a resource for its loader. */
export const virtualImport = (filepath: string, code: string, noopFile: string) => {
  const source = code.match(new RegExp(`"([^"]+${noopFile.replaceAll(".", "\\.")}\\?filepath=[^"]+)"`))![1];
  return path.resolve(path.dirname(filepath), source);
};
