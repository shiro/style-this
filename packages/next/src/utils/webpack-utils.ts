import type * as Webpack from 'webpack';

type CssModuleType = {
  auto: boolean | RegExp | ((resourcePath: string) => boolean);
  exportGlobals: boolean;
  exportLocalsConvention:
    | 'asIs'
    | 'camelCase'
    | 'camelCaseOnly'
    | 'dashes'
    | 'dashesOnly'
    | ((name: string) => string);
  exportOnlyLocals: boolean;
  getLocalIdent: (
    context: Webpack.LoaderContext<unknown>,
    localIdentName: string,
    exportName: string,
    options: object,
  ) => string;
  localIdentContext: string;
  localIdentHashDigest: string;
  localIdentHashFunction: string;
  localIdentHashSalt: string;
  localIdentName: string;
  localIdentRegExp: string | RegExp;
  mode:
    | 'local'
    | 'global'
    | 'pure'
    | 'icss'
    | ((resourcePath: string) => 'local' | 'global' | 'pure' | 'icss');
  namedExport: boolean;
};

export function isCssModule(
  rule: Webpack.RuleSetRule,
): rule is Webpack.RuleSetRule & { options: { modules: CssModuleType } } {
  return (
    rule.options &&
    typeof rule.options === 'object' &&
    rule.options.modules &&
    typeof rule.options.modules.getLocalIdent === 'function'
  );
}

// a `css-loader` path segment, e.g. Next's `.../loaders/css-loader/src/index.js` or the bare package name,
// but not `postcss-loader` or `lightningcss-loader`
const regexCssLoader = /(^|[\\/])css-loader([\\/?]|$)/;

export function isCssLoader(rule: Webpack.RuleSetRule): boolean {
  return typeof rule?.loader === 'string' && regexCssLoader.test(rule.loader);
}

const regexLightningCssLoader = /[\\/]lightningcss-loader[\\/]/;

/** Next's `lightningcss-loader` of CSS modules for the client, the server only exports the class names. */
export function isLightningCssClientModule(
  rule: Webpack.RuleSetUseItem | undefined | null | false | 0,
): rule is { loader: string; options: { modules: Partial<CssModuleType> } } {
  return (
    !!rule &&
    typeof rule === 'object' &&
    typeof rule.loader === 'string' &&
    regexLightningCssLoader.test(rule.loader) &&
    typeof rule.options === 'object' &&
    typeof rule.options.modules === 'object' &&
    !rule.options.modules.exportOnlyLocals
  );
}
