---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - **Breaking:** global styles are declared with `` css.global = css`...` `` (a top level statement, compiled away) instead of a `_Global`-prefixed variable, which tripped `noUnusedLocals`. `_Global` variables are now regular scoped styles
  - Other uses of `css.global` fail the transform with a located error
