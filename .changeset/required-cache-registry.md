---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - **Breaking:** the `cacheRegistry` option of `Transformer` (`@style-this/core/compiler`) is now required and must have an `initializeRefs` function, the CSS couldn't be read without it. The unusable `CacheRegistry` export is removed, implement `JsCacheRegistry` instead
