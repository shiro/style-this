---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - **Breaking:** interpolating a Promise or a function (with the default `toString`) into a `css`/`style` template is now a located evaluation error, instead of silently emitting `[object Promise]` or the function's source into the CSS. Values with their own `toString`/`Symbol.toPrimitive` still work, and function expressions in styled components are still dynamic styles
