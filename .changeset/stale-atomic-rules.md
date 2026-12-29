---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - vite: `vite build --watch` drops the atomic rules of changed and removed styles, they stayed in the atomic stylesheet until it was restarted. The dev server still keeps them, they'd be missing until the modules with the new class names are loaded
