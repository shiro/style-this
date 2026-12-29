---
title: "@style-this/vite"
description: Vite plugin options.
sidebar:
  order: 3
---

Requires Vite 6 or newer.

```ts
import styleThis, { DefaultImport, type StyleThisViteOptions } from "@style-this/vite";

styleThis(options?: StyleThisViteOptions): Plugin
```

The plugin is named `vite:style-this` and runs with `enforce: "pre"`. Its transform has `order: "pre"`, so
it runs before framework compilers (React, Solid, Svelte) wherever the plugin is listed.

## Options

### `filter`

- Type: `Filter | Filter[]` where `Filter = RegExp | ((filepath: string) => boolean)`
- Default: `[]` (every supported file)

Files to transform. A file is transformed if **any** filter matches. Regardless of the filter, only
JS/TS (`.js`, `.jsx`, `.ts`, `.tsx`, `.mjs`, `.cjs`, `.mts`, `.cts`) and `.svelte` files outside
`node_modules` are considered.

Narrowing the filter to the files that contain styles (e.g. `/\.tsx$/`) speeds up builds.

```ts
styleThis({ filter: [/\.tsx$/, (file) => file.endsWith(".styles.ts")] });
```

### `atomic`

- Type: `boolean`
- Default: `false`

Enables [atomic CSS](/guides/atomic-css/) output, wrapped in `@layer utilities`. Requires
`import "@style-this/core/atomic"` in your app.

Atomic mode is turned off when [`cssExtension`](#cssextension) isn't `css` or `*.css` (e.g. `scss`, `less`,
`pcss`): atomic mode splits a block into declarations and validates them as CSS, which preprocessor syntax breaks. A
warning is reported and the styles are emitted as in default mode.

### `ignoredImports`

- Type: `Record<string, true | (string | typeof DefaultImport)[]>`

Imports to skip during build-time evaluation, keyed by the specifier as written in the source.
`true` ignores the whole module, an array ignores the listed imported names (aliases don't matter),
`DefaultImport` stands for the default import. See
[Ignoring imports](/guides/evaluation/#ignoring-imports).

### `cssExtension`

- Type: `string`
- Default: `"css"`

Extension of the generated virtual stylesheets (`<file>.<cssExtension>`).

Set it to `scss`, `less` etc. to run a preprocessor on them. Only `css` (and `*.css`) stylesheets get unclosed brackets
and comments closed. Other extensions (`scss`, `less`, `pcss`, ...) turn [`atomic`](#atomic) off.

### `debug`

- Type: `boolean`
- Default: `false`

Logs every transform with a `[style-this]` prefix and keeps the generated evaluation programs for
inspection.

### `useRequire`

- Type: `boolean`

Makes the generated evaluation programs load dependencies with `require` instead of dynamic
`import`. Leave unset unless you hit module loading issues with CommonJS-only dependencies.

## Config changes

The plugin adjusts your Vite config:

- adds `@style-this/core/compiler` to `optimizeDeps.include`
- adds `@style-this/core` to `ssr.noExternal` (unless it's `true`), so the atomic entrypoint
  resolves during SSR

## Virtual modules

| Id | Content |
| --- | --- |
| `virtual:style-this:<file>.<cssExtension>` | per-file stylesheet, e.g. `Button.tsx.css` or `Card.svelte.css` |
| `virtual:style-this:<file>.style-this.js` | class name exports (atomic mode) |
| `@style-this/core/atomic` | atomic stylesheet (layer order and `@layer utilities`) |

In atomic builds the atomic CSS is part of the stylesheet of the chunk importing `@style-this/core/atomic`
(the single bundled stylesheet without CSS code splitting, the default in library mode), at the position of
the import like in dev. Like any other CSS, it's processed by your PostCSS config, minified and hashed with the
rest of the stylesheet. Without the import the atomic CSS is dropped with a warning.

The atomic CSS is only complete once all modules are transformed, which limits the plugins that see it in builds:

| Processing | Dev | Build |
| --- | --- | --- |
| Vite's CSS handling (PostCSS config or Lightning CSS, `url()`) | yes | yes |
| minification (`build.cssMinify`) | - | yes |
| CSS `transform` hooks of other plugins, e.g. `@tailwindcss/vite` | yes | no, they only get the layer order |
| `renderChunk`, `generateBundle` and `writeBundle` hooks of plugins that run after Vite's CSS plugin | - | yes, as part of the stylesheet |

This only applies to the atomic stylesheet. The per-file stylesheets go through all plugins in both. To process the
atomic CSS in builds as well, use a PostCSS plugin, e.g. `@tailwindcss/postcss`.

Import the atomic entrypoint without a query. The `?inline`, `?url` and `?raw` variants aren't supported:

```ts
import "@style-this/core/atomic"; // the only supported form
import atomicCss from "@style-this/core/atomic?inline"; // unsupported
```

In builds they don't contain the atomic CSS and the build warns about them. In dev `?inline` throws, `?raw` and `?url`
return a file of the package. Only SSR frameworks can inline the styles in dev, by adding `?inline` to the resolved
module id.
