---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Evaluating `css`, `style` or `extraClass` as a value (`const tag = css`) in code that styles depend on fails with a located error that says how to use them
