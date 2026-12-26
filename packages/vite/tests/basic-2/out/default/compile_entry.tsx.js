// /packages/vite/tests/basic-2/entry.tsx: {"a", "b", "css", "foo"}
"use strict";
let foo = "red";
let a = new String("a-j0523w");
a.css = `background: ${__styleThis_interpolation(foo)};`;
let b = new String("b-w5irkh");
b.css = `background: ${__styleThis_interpolation(foo)};`;
return [
`.a-j0523w {
${a.css}
}`,
`.b-w5irkh {
${b.css}
}`
];
