---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Atomic mode: `border-color`, `border-width` and `border-style` override the ones of an earlier border side, `border-top: 1px solid gray; border-color: red` has a red top border like in default mode. Sides (`border-top`, `border-inline`, ...) are split into their width, style and color for it, if it's certain what each part is, which it isn't for `border-top: var(--border)` or a style function
  - Atomic mode: they also override earlier logical longhands, e.g. `border-inline-start-color`
  - Atomic mode: a style with a declaration that can't override an earlier one now fails to build, e.g. `border-color` after `border-top: var(--border)` or `white-space` after `text-wrap`, declare it first and set only what's needed after it
