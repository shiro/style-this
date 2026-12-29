---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - vite: `vite build --watch` evaluates changed styles, and styles depending on a changed file, again. It emitted the CSS of the first build until it was restarted
