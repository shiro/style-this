---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - **Breaking:** styles in an object are named after the variable and their property, `` const ui = { Card: styled.div`...` } `` generates `ui-Card-…` instead of `ui-…` (nested objects use the whole path, computed keys and keys that aren't valid in class names are left out). `css` in an object gets this readable name instead of a generated one. Generated class names change
