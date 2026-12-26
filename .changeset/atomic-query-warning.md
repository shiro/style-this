---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - vite: atomic builds warn when `@style-this/core/atomic` is imported with a query (`?inline`, `?url`, `?raw`), these variants don't contain the atomic CSS in builds (documented)
