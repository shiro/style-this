---
title: Atomic CSS
description: Emit one deduplicated class per declaration, in a utilities cascade layer.
sidebar:
  order: 5
---

In atomic mode every top-level declaration of a [supported property](#output) becomes its own class,
shared by every style using the same declaration. CSS size then grows with the number of *unique
declarations* instead of the number of components. Your code stays the same, only the output
changes.

## Enabling

1. Turn it on in your bundler integration:

   ```ts title="vite.config.ts"
   styleThis({ atomic: true });
   ```

   ```js title="webpack.config.js"
   new StyleThisPlugin({ atomic: true });
   ```

   ```js title="next.config.mjs"
   withStyleThis(nextConfig, { atomic: true });
   ```

2. Import the atomic entrypoint **once**, in your app's root module (root layout, `_app`, `App.tsx`,
   ...):

   ```tsx title="src/App.tsx"
   import "@style-this/core/atomic";
   ```

   It marks where the atomic CSS and its [cascade layers](#cascade-layers) are loaded. In default
   mode the import is a no-op, so keep it and toggle the mode from config.

## Output

```ts
const inner = css`
  background: red;
  padding: 10px;
`;

const outer = css`
  width: 100%;

  .${inner} {
    background: coral;
  }

  @media (max-width: 500px) {
    .${inner} {
      background: blue;
    }
  }
`;
```

```ts title="class names"
inner === "inner-oty7sd bg-GsBIw p-VSGpc";
outer === "outer-mvwhqz w-Yb3Gw";
```

```css title="atomic CSS"
@layer theme, base, components, utilities;
@layer utilities {
  .bg-GsBIw { background: red }
  .p-VSGpc { padding: 10px }
  .w-Yb3Gw { width: 100% }
}
```

```css title="per-file CSS"
.outer-mvwhqz {
  .inner-oty7sd {
    background: coral;
  }
  @media (max-width: 500px) {
    .inner-oty7sd {
      background: blue;
    }
  }
}
```

- Atomic classes are named `<property prefix>-<hash>`, e.g. `bg-…` for `background`. The hash
  always starts with an uppercase letter, so they can't be confused with hand-written classes like
  `bg-light`.
- Every style keeps its unique class (`inner-oty7sd`), so it can still be
  [referenced in selectors](/guides/css/#referencing-other-styles).
- **Nested rules and at-rules aren't atomized.** They stay in the per-file CSS, scoped to the unique
  class. Same for [global styles](/guides/css/#global-styles). They're unlayered, so they also win against
  declarations written after them: with `@media … { color: blue; } color: green;` the color is `blue` in atomic mode,
  but `green` in default mode. Write declarations first.
- Dynamic declarations of [styled components](/guides/styled-components/#dynamic-styles-with-styleprops)
  are atomized too, e.g. `.p-NM_En { padding: var(--var1-4lyfgx) }`.
- **`!important` declarations aren't atomized.** [Layers](#cascade-layers) reverse the cascade of
  `!important`, so a layered one would beat the unlayered `!important` of nested rules like
  `&.active { … }` that are meant to override it.
- **Only properties with a prefix are atomized.** Custom properties (`--accent`), vendor-prefixed
  and less common properties stay in the per-file CSS. Their classes couldn't be de-duplicated by
  property, so the winner among them would be arbitrary.

### Where the atomic CSS is loaded

- **Vite**: all atomic rules are collected into one stylesheet, served by the
  `@style-this/core/atomic` import. In builds it's part of the stylesheet of the chunk containing
  that import, and [only PostCSS](/reference/vite/#virtual-modules) processes it, not other plugins. Query variants like `?inline` [aren't supported](/reference/vite/#virtual-modules)
  there.
- **webpack and Next.js**: there's no step that collects the CSS of all files, so every file's
  stylesheet includes the atomic rules it uses. The `@style-this/core/atomic` import only declares
  the layer order.

The cascade works the same either way.

## Overriding styles

Two styles can set the same property through different classes, so plain string concatenation
gives order-dependent results. Use [`mergeStyles`](/guides/merging-styles/), which keeps only the
last atomic class per property:

```tsx
import { mergeStyles } from "@style-this/core";

<span className={mergeStyles(colorStyle, highlightStyle)} />;
```

Styled components do this automatically for `className` / `class` and for
[extended components](/guides/styled-components/#extending-components).

### Overlapping properties

A single style renders the same in atomic mode as in default mode. Where the compiler can't guarantee
that, the build fails with an error saying how to rewrite the style, apart from the
[exceptions](#exceptions) below.

Atomic classes of different properties setting the same longhand (`padding` and `padding-top`)
follow a fixed precedence, not the order of classes or declarations: **the property setting fewer
longhands wins, and on a tie the physical property wins against the logical one.** Logical properties overlap
physical ones depending on the writing mode (`padding-inline` sets `padding-left`/`-right` in
horizontal text, `padding-top`/`-bottom` in vertical text), so they're always ordered. Highest
precedence first:

- `padding-top` > `padding-inline-start` > `padding-inline` > `padding`, same for `margin`, `inset`
  (`top`, ...) and `border-radius` corners (`border-top-left-radius` > `border-start-start-radius`)
- `border-top-width` > `border-inline-start-width` > `border-inline-width` > `border-top` >
  `border-inline-start` > `border-inline` > `border-width` > `border`, same for `-style` and `-color`
- `overflow-x` > `overflow-inline` > `overflow`, `width` > `inline-size` (same for heights and
  `min-`/`max-` sizes), `text-wrap` > `white-space`
- longhands win against their shorthands in general (`flex-grow` > `flex`)

The Vite stylesheet orders rules by precedence, webpack and Next.js stylesheets put them into nested
rank layers (`r0`, `r1`, ...) inside `utilities`.

Longhands winning matches regular CSS when the longhand comes later. When the shorthand comes later,
both `mergeStyles` and the compiler (within a style) drop the earlier longhands it fully overrides:
`padding-top: 8px` followed by `padding: 0` gives `padding: 0`, like in default mode.

Partly overlapping properties are kept, as each sets values the other doesn't. A later one that can't
override an earlier one is an error: write `white-space: nowrap; text-wrap-style: balance` instead of
`text-wrap: balance; white-space: nowrap`.

Border sides (`border-top`, `border-inline`, ...) are split into their width, style and color, which
`border-width`, `border-style` and `border-color` fully override. `border-top: 1px solid gray` followed
by `border-color: red` keeps the top width and style, and its color is `red` like in default mode.

A side is split if it's certain what each part is: `border-top: 1px solid var(--c)` is.
`border-top: var(--border)`, values with a styled component's function (`` 1px solid ${fn} ``) and
values the compiler doesn't know (`contrast-color()`) aren't, so a later `border-color` is an error.
Write `border-color: red; border-top: var(--border); border-top-color: red` instead.

#### Exceptions

The result can differ from default mode, without an error:

- **Several classes on one element**: precedence decides, not the order of classes. `mergeStyles`
  drops the classes a later one fully covers.
- **CSS outside of style-this**: unlayered CSS wins against atomic CSS.
- **Variables without a valid value**: split parts are independent, with an undefined `--c`,
  `border-top: 1px solid var(--c)` gives a border in the text color.
- **Logical and physical properties**: which values they share depends on the writing mode.
  `padding-left: 0; padding-inline: 8px` gives a left padding of `0` in atomic mode, but `8px` in
  default mode with horizontal left-to-right text.
- **Properties and rules that aren't atomized** win against atomic declarations after them: `all`, old and
  prefixed names (`grid-gap`, `-webkit-box-shadow`, `word-wrap`), nested rules and at-rules.
- **Invalid shorthands** still override earlier declarations, browsers then ignore both.

## Cascade layers

Atomic classes live in the `utilities` [cascade layer](https://developer.mozilla.org/docs/Web/CSS/@layer),
declared after a default order of `theme, base, components, utilities`. Layered rules always lose
against unlayered ones, regardless of specificity or position, so:

- **Per-file CSS beats atomic CSS.** Nested rules, at-rules and global styles (unlayered) override
  atomic declarations, which makes [contextual overrides](/examples/variants/#contextual-overrides)
  reliable.
- **Your own unlayered CSS beats atomic CSS too.** Put resets and base styles into a lower layer so
  atomic classes can override them:

  ```css title="src/app.css"
  @layer base {
    h1 {
      font-size: 4rem;
    }
  }
  ```

- **Dev and build behave the same.** The cascade doesn't depend on where the atomic CSS ends up in
  the bundle.

The layer names match Tailwind CSS v4, so both can be used side by side.

### Custom layer order

Declare your own order before the atomic entrypoint is imported. The first declaration of a layer
fixes its position, so the default statement then has no effect.

```css title="src/app.css"
@layer reset, base, components, utilities, overrides;
```

```tsx title="src/App.tsx"
import "./app.css";
import "@style-this/core/atomic";
```

Default layers missing from your order (`theme` above) are appended after yours.

## Source maps and HMR

With the Vite plugin, atomic rules carry source map markers back to the template they came from,
and the atomic stylesheet is hot-updated whenever a module contributes new declarations, see
[HMR & source maps](/guides/hmr-and-sourcemaps/).
