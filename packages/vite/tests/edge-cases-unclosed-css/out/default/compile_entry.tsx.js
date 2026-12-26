// /packages/vite/tests/edge-cases-unclosed-css/entry.tsx: {"__styleThis_global_1", "balanced", "block", "bracket", "comment", "css", "interpolated", "paren", "surplus", "url"}
"use strict";
let paren = new String("paren-741yrw");
paren.css = `width: calc(1px + 2px;`;
let url = new String("url-fwlinw");
url.css = `background: url(image.png;`;
let bracket = new String("bracket-8x6bgp");
bracket.css = `&[href { color: red; }`;
let block = new String("block-bw9evs");
block.css = `&:hover {
    color: blue;`;
let comment = new String("comment-pyfspm");
comment.css = `color: green; /* unclosed`;
let interpolated = new String("interpolated-e7c1q7");
interpolated.css = `${__styleThis_interpolation(comment.css)}
  color: yellow;`;
let surplus = new String("surplus-q78len");
surplus.css = `color: red; }`;
let __styleThis_global_1 = new String("__styleThis_global_1");
__styleThis_global_1.css = `body { margin: 0;`;
let balanced = new String("balanced-0xij0d");
balanced.css = `content: "("; /* ( */`;
return [
`.paren-741yrw {
${paren.css}
}`,
`.url-fwlinw {
${url.css}
}`,
`.bracket-8x6bgp {
${bracket.css}
}`,
`.block-bw9evs {
${block.css}
}`,
`.comment-pyfspm {
${comment.css}
}`,
`.interpolated-e7c1q7 {
${interpolated.css}
}`,
`.surplus-q78len {
${surplus.css}
}`,
`${__styleThis_global_1.css}
`,
`.balanced-0xij0d {
${balanced.css}
}`
];
