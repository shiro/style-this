# Compiler changes

**Hard rule:** a single style renders the same in atomic mode as in default mode. If the compiler
can't guarantee it, the build fails with an error saying how to rewrite it.

- Never guess what a value means.
- Never let the output differ silently.
- Prefer an error that names the rewrite.
- New exceptions need the maintainer's decision.

Exceptions: several classes on one element (precedence decides, `mergeStyles` drops what's fully
covered), CSS outside of style-this (unlayered CSS wins against atomic CSS), variables without a
valid value, and logical against physical properties (writing mode).

Implemented in `packages/core/native/src/compiler/atomic.rs` (`split_border_sides`,
`order_conflict`).

The check doesn't cover everything yet: logical/physical mixes, old property names (`grid-gap`,
`-webkit-box-shadow`, `word-wrap`), `all`, declarations after a nested block, and invalid values that
lightningcss accepts (`calc(1) solid red`) or that override earlier declarations (`border: 1px foo`).
