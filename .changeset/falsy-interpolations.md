---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - **Breaking:** `false`, `null` and `undefined` render nothing in `css`, `style` and `styled` templates instead of the word, so `${isLarge && "padding: 16px;"}` works. The types of `style` and `styled` accept them. Where the word is wanted, e.g. in `[aria-expanded="${open}"]` or a custom property, use `String(value)`
