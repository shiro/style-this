---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Next Turbopack: `import x from "lib"` of a CommonJS package is its `module.exports` in evaluated code, it was `undefined`. Packages marked with `__esModule` keep their `default` export
