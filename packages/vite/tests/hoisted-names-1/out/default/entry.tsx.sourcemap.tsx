// {
//   "version": 3,
//   "file": "/packages/vite/tests/hoisted-names-1/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/hoisted-names-1/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css } from \"@style-this/core\";\n\n// locals used by styles are hoisted into the evaluated program under generated names,\n// `.name` has to be the one written here\nexport function Card() {\n  function accent() {}\n  class Box {}\n  const arrow = () => 1;\n  const anonymous = function () {};\n  const Anonymous = class {};\n  const named = function inner(): unknown {\n    return inner;\n  };\n  const NamedClass = class Own {};\n  const asserted = (() => 1) as () => number;\n  const { fallback = () => 1 } = {} as { fallback?: () => number };\n\n  const card = css`\n    --declaration: ${accent.name};\n    --class: ${Box.name};\n    --arrow: ${arrow.name};\n    --anonymous-function: ${anonymous.name};\n    --anonymous-class: ${Anonymous.name};\n    --named-function: ${named.name};\n    --named-class: ${NamedClass.name};\n    --asserted: ${asserted.name};\n    --default: ${fallback.name};\n    --read-before-declaration: ${late.name};\n  `;\n\n  function late() {}\n\n  return card;\n}\n"
//   ],
//   "names": [],
//   "mappings": "AAiBe"
// }

import { css } from "@style-this/core";

// locals used by styles are hoisted into the evaluated program under generated names,
// `.name` has to be the one written here
export function Card() {
  function accent() {}
  class Box {}
  const arrow = () => 1;
  const anonymous = function () {};
  const Anonymous = class {};
  const named = function inner(): unknown {
    return inner;
  };
  const NamedClass = class Own {};
  const asserted = (() => 1) as () => number;
  const { fallback = () => 1 } = {} as { fallback?: () => number };

  const card = css`
    --declaration: ${accent.name};
    --class: ${Box.name};
    --arrow: ${arrow.name};
    --anonymous-function: ${anonymous.name};
    --anonymous-class: ${Anonymous.name};
    --named-function: ${named.name};
    --named-class: ${NamedClass.name};
    --asserted: ${asserted.name};
    --default: ${fallback.name};
    --read-before-declaration: ${late.name};
  `;

  function late() {}

  return card;
}
