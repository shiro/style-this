---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - **Breaking:** JSX that runs while evaluating styles (`{ size: 4, icon: <Icon /> }` with `${icon.size}`) fails with a located error in every framework, move the value the style needs out of it. JSX that does not run, e.g. in a component or function, is fine
