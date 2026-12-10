---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Warn when a style uses a variable that's assigned more than once (an assignment or another `var` declaration), it may be evaluated with a different value than at runtime
  - Compiler API: `transform` takes an `onWarning` callback, receiving located warnings of the transform and its dependency evaluations
