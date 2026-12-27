import type { Configuration } from "webpack";

/**
 * Adds the mode to the version of webpack's filesystem cache. The cache isn't keyed on the options of loaders and
 * plugins, so it would be reused if `atomic` changes without editing the config, e.g. when set from an env var.
 */
export const addCacheVersion = (cache: Configuration["cache"], atomic: boolean) => {
  if (typeof cache !== "object" || cache.type !== "filesystem") return;
  cache.version = `${cache.version ?? ""}|style-this-atomic:${atomic}`;
};
