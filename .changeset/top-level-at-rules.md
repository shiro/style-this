---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - `@keyframes`, `@font-face`, `@property` and other at-rules that only work at the top level can be written in a `css` or `styled` template, they are moved out of the generated class. Their names are global, so ones that had no effect before can now override others of the same name
