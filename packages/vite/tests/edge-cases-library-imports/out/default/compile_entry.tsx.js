// /packages/vite/tests/edge-cases-library-imports/entry.tsx: {"a", "b", "css", "getNumber", "joinStyles"}
"use strict";
let { getNumber } = require("/packages/vite/tests/edge-cases-library-imports/node_modules/some_lib/index.js");
let { joinStyles } = require("/packages/core/dist/index.mjs");
let a = new String("a-4t638l");
a.css = `margin: ${getNumber()};`;
let b = new String("b-tej8d6");
b.css = `content: "${joinStyles("x", "y")}";`;
return [
`.a-4t638l {
${a.css}
}`,
`.b-tej8d6 {
${b.css}
}`
];
