// internal helpers shared by the bundler plugins (`@style-this/vite`, `@style-this/webpack`, `@style-this/next`)
import { readFile } from "fs/promises";
import type { CssCacheEntry, CssSourceMapData } from "./compiler";

/**
 * Whether `filepath` is inside any `node_modules`, e.g. the workspace root's in monorepos. `/` and `\`
 * separators are both accepted on Windows.
 */
export const isInNodeModules = (filepath: string) => /[\\/]node_modules[\\/]/.test(filepath);

/**
 * The source of the module `id` resolved to `filepath`, for the compiler to evaluate. `undefined` for
 * dependencies (and `@style-this/*`), the transformer requires them as-is, and for files that can't be read.
 */
export const readSourceFile = async (id: string, filepath: string) => {
  if (isInNodeModules(filepath) || id.startsWith("@style-this/")) return undefined;
  return readFile(filepath, "utf-8").catch(() => undefined);
};

/**
 * Atomic CSS goes into the `utilities` layer, after a default Tailwind-like layer order. Users can override the
 * order by declaring their own `@layer` statement before the atomic entrypoint is imported. The static
 * `style-this.atomic-layers.css` files of the webpack and Next plugins must match it.
 */
export const atomicLayerOrder = "@layer theme, base, components, utilities;";

/** See `rank_layered_atomic_css` for the layers nested in `utilities`. */
export const wrapAtomicCss = (css: string) => `${atomicLayerOrder}\n@layer utilities {\n${css}\n}`;

/**
 * A pending cache entry for the CSS or atomic module evaluated from `code`, the compiler resolves it.
 * `onResolve` runs for the first resolution only, invalidated entries are resolved early and the results of
 * their outdated evaluations must be ignored.
 */
export const createCssCacheEntry = (
  code: string,
  onResolve?: (value: string | Error, sourcemapData?: CssSourceMapData, filepath?: string) => void,
): CssCacheEntry => {
  let resolve: CssCacheEntry["resolve"] | undefined;
  let settled = false;
  const entry = new Promise((_resolve) => {
    resolve = (value, sourcemapData, filepath) => {
      if (settled) return;
      settled = true;
      onResolve?.(value, sourcemapData, filepath);
      _resolve(value);
    };
  }) as CssCacheEntry;
  entry.resolve = resolve!;
  entry.code = code;
  return entry;
};
