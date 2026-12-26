---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Close brackets and comments a `css` block leaves open in default mode, and in `css.global` in atomic mode, they swallowed the rules after it in the stylesheet. Only for `cssExtension: "css"` (or `*.css`), the stylesheets of preprocessors (`scss`, `less`, ...) are emitted as written in default mode, and so is a rule with a `//` comment. Atomic mode doesn't support preprocessor syntax
