---
"@style-this/core": patch
"@style-this/next": patch
"@style-this/react": patch
"@style-this/solid": patch
"@style-this/vite": patch
"@style-this/webpack": patch
---

Lockstep release of all packages.
  - Resolve relative urls (`url(./x)`, `url(../x)`) in styles from the file they're written in, Vite left them unresolved and webpack failed the build. The new `resolveCssUrl` option of `Transformer` replaces them. Relative urls that relied on a Vite alias starting with `./`, on `../` into `public`, or on css-loader's `url: false`/`url.filter` have to be written without `./`
