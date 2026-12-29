---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Compile parenthesized and TypeScript-wrapped tags, `` (css)`…` `` and `` css!`…` ``, they threw at runtime. This includes wrapped `styled`, namespace imports and `extraClass`: `` (styled).div`…` ``, `` (styled as any)("div")`…` ``, `` (ns as any).css`…` `` and `${(extraClass)("a")}`
