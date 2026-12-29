---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Support `import.meta` in evaluated code, using it threw `Cannot use 'import.meta' outside a module`. It has `url`, `filename` and `dirname`, with Vite also `env`. The new `importMeta` option of `Transformer` adds properties
