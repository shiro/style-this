---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - vite: the compiler and its wasm are no longer pre-bundled for the browser on a cold start of the dev server, nothing there uses them
