---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Types: a style function annotated with `(p: { props: any }) => …` no longer makes `props` a required style prop, the component keeps its static `.css`
