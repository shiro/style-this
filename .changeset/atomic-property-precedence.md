---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Atomic mode: order partly overlapping properties (`padding-inline` and `padding-left`, `border-top: var(--border)` and `border-color`, logical and physical properties) by a fixed precedence instead of their class names: the property setting fewer longhands wins, on a tie the physical one. This changes the `@layer rN` rank layers of atomic rules, class names are unchanged
  - Atomic mode: atomize `inline-size`, `block-size` and their `min-`/`max-` variants, so they follow the same precedence against `width` and `height` instead of always winning
