import path from "path";
import { fileURLToPath } from "url";
import type { Compiler } from "webpack";
import { addCacheVersion } from "./cache";
import { noopAtomicCssFile, regexNoopCss, webpackLoaderConfig, type LoaderOptions } from "./loaders/consts";
import { addStyleThisRules } from "./loaders/rules";
import { dropRemovedFiles } from "./loaders/transform";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

export type StyleThisWebpackOptions = LoaderOptions;

/**
 * Transforms the JS/TS modules outside `node_modules`. Their CSS is imported as `.css` files, so it
 * goes through the CSS rules of the config (e.g. `css-loader` with `mini-css-extract-plugin`).
 */
export class StyleThisPlugin {
  constructor(private options: StyleThisWebpackOptions = {}) {}

  apply(compiler: Compiler) {
    const { module, resolve, cache } = compiler.options;
    const options = this.options;

    addCacheVersion(cache, options.atomic ?? false);

    addStyleThisRules(resolve, module.rules, {
      loaderDir: path.resolve(__dirname, "loaders"),
      options,
      noopAtomicCssFile: noopAtomicCssFile(options.atomic ?? false),
      regexNoopCss,
    });

    dropRemovedFiles(compiler, webpackLoaderConfig(options));
  }
}
