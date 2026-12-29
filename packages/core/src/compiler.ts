import initWasm, { initialize } from "../native/pkg/style_this.js";
import wasm from "../native/pkg/style_this_bg.wasm";

import { Transformer as _Transformer } from "../native/pkg/style_this.js";

/**
 * JS side cache the compiler resolves CSS and atomic modules into, `initializeRefs` must store the
 * CSS and atomic `Map`s on `globalThis` under the given names.
 */
export interface JsCacheRegistry {
  initializeRefs(cssRef: string, atomicRef: string): void;
}

export interface Transformer extends Omit<_Transformer, "transform"> {
  transform(
    code: string,
    filepath: string,
    skipCssEval: boolean,
    loadFile?: (id: string, importer: string) => Promise<[string, string]>,
    /**
     * Receives the warnings of this transform and of its dependency evaluations, the latter may come after the
     * transform resolved. They're located like transform errors, see `locateTransformError`.
     */
    onWarning?: (warning: Error) => void,
  ): Promise<
    | {
      code: string;
      sourcemap: string;
    }
    | undefined
  >;
}

/** Offsets are UTF-8 byte offsets */
export type CssSourceMapData = Array<{
  /** Start of the declaration's rule in the CSS */
  cssOffset: number;
  /** Start of the declaration in the source */
  start: number;
}>;

export type CssCacheEntry = Promise<string | Error> & {
  resolve: (
    value: string | Error,
    sourcemapData?: CssSourceMapData,
    filepath?: string,
  ) => void;
  code: string;
};

/** @deprecated Use `CssCacheEntry`. */
export type CssCachEntry = CssCacheEntry;

// fix types on rust-generated types
export const Transformer = _Transformer as unknown as new (opts: {
  cwd: string;
  ignoredImports: Record<string, string[]>;

  loadFile: (filepath: string, importer: string) => Promise<[string, string]>;
  createRequire?: (filename: string) => NodeRequire;
  /** Properties of the `import.meta` of an evaluated file, in addition to `url`, `filename` and `dirname`. */
  importMeta?: (filepath: string) => object;

  cacheRegistry: JsCacheRegistry;

  cssExtension: string;
  useRequire?: boolean;
  debug?: boolean;
  atomic?: boolean;
  onDebugVirtualModule?: (name: string, code: string) => void;
  /**
   * Overrides the import specifier of the virtual modules inserted into `filepath` (defaults to
   * `virtual:style-this:...`), for bundlers that can't resolve virtual modules.
   */
  resolveVirtualImport?: (kind: VirtualImportKind, filepath: string) => string;
  /** Replaces the relative urls (`./` and `../`) in the CSS of `filepath`, they're kept as written by default. */
  resolveCssUrl?: (url: string, filepath: string) => string;
}) => Transformer;

export type VirtualImportKind = "css" | "atomicProgram";

export const initializeStyleThis = async () => {
  const instance = await (wasm as unknown as () => Promise<WebAssembly.Instance>)();
  await initWasm({ module_or_path: instance });
  initialize();
};
