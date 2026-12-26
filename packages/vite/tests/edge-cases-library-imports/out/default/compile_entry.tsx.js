// /packages/vite/tests/edge-cases-library-imports/entry.tsx: {"a", "b", "c", "cjs", "css", "getNumber", "getSize", "joinStyles"}
"use strict";
let { joinStyles } = await import("file:///packages/core/dist/index.mjs");
let { getNumber } = await import("file:///packages/vite/tests/edge-cases-library-imports/node_modules/some_lib/index.js");
let { default: cjs } = await import("file:///packages/vite/tests/edge-cases-library-imports/node_modules/cjs_lib/index.js");
let { getSize } = await import("file:///packages/vite/tests/edge-cases-library-imports/node_modules/cjs_lib/index.js");
let a = new String("a-6rw5yr");
a.css = `margin: ${__styleThis_interpolation(getNumber())};`;
let b = new String("b-4t638l");
b.css = `content: "${__styleThis_interpolation(joinStyles("x", "y"))}";`;
let c = new String("c-tej8d6");
c.css = `content: "${__styleThis_interpolation(cjs.name)}";
  width: ${__styleThis_interpolation(getSize())}px;`;
return [
`.a-6rw5yr {
${a.css}
}`,
`.b-4t638l {
${b.css}
}`,
`.c-tej8d6 {
${c.css}
}`
];
