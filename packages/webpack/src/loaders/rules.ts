import path from "path";
import type { Configuration, ResolveOptions, RuleSetRule } from "webpack";
import { regexFilepathQuery, regexNoopAtomicProgram, transformRuleConditions } from "./consts";

export type StyleThisRulesOptions = {
  /** Directory of the built `transformLoader.mjs`, `cssLoader.mjs` and `atomicProgramLoader.mjs`. */
  loaderDir: string;
  /** The options of the loaders. */
  options: object;
  /** What `@style-this/core/atomic` resolves to. */
  noopAtomicCssFile: string;
  /** The noop CSS files the generated CSS imports point at. */
  regexNoopCss: RegExp;
  /** The queries of the files the transform loader runs on, defaults to none. */
  transformResourceQuery?: RuleSetRule["resourceQuery"];
};

/**
 * Aliases `@style-this/core/atomic` and adds the loader rules, they run before the loaders of the config's rules
 * for the same files.
 */
export const addStyleThisRules = (
  resolve: ResolveOptions,
  rules: NonNullable<NonNullable<Configuration["module"]>["rules"]>,
  { loaderDir, options, noopAtomicCssFile, regexNoopCss, transformResourceQuery }: StyleThisRulesOptions,
) => {
  resolve.alias = {
    ...(resolve.alias as Record<string, string>),
    "@style-this/core/atomic$": noopAtomicCssFile,
  };

  rules.push(
    {
      test: regexNoopCss,
      resourceQuery: regexFilepathQuery,
      loader: path.resolve(loaderDir, "./cssLoader.mjs"),
      options,
    },
    {
      test: regexNoopAtomicProgram,
      resourceQuery: regexFilepathQuery,
      loader: path.resolve(loaderDir, "./atomicProgramLoader.mjs"),
      options,
    },
    {
      ...transformRuleConditions,
      ...(transformResourceQuery && { resourceQuery: transformResourceQuery }),
      loader: path.resolve(loaderDir, "./transformLoader.mjs"),
      options,
    },
  );
};
