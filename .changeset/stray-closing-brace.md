---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Atomic mode: a `}` without a `{` in a `css` block is dropped and ends the declaration before it. The declarations after it weren't atomized, and the brace closed the generated rule early, which dropped the rule after it
  - Warn about a `}` without a `{` in a `css` block or `css.global`. In default mode the styles after it aren't part of the class, and it can break the next rule
