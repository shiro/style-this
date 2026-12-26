---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - vite: `atomic` is turned off when `cssExtension` isn't `css`/`*.css` (`scss`, `less`, ...), the plugin warns and emits the styles like in default mode. Atomic mode split the CSS of a block into declarations and validated them as CSS, so preprocessor syntax (`$var`, `#{}`, `//` comments) was corrupted and ended up in the shared atomic stylesheet
