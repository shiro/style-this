// /packages/vite/tests/atomic-media-query-1/entry.tsx: {"css", "innerStyle", "outerStyle"}
"use strict";
let innerStyle = new String("innerStyle-oty7sd");
innerStyle.css = `background: red;
  padding: 10px;`;
let outerStyle = new String("outerStyle-mvwhqz");
outerStyle.css = `width: 100%;
  .${__styleThis_interpolation(innerStyle)} {
    background: coral;
  }
  @media (max-width: 500px) {
    .${__styleThis_interpolation(innerStyle)} {
      background: blue;
    }
  }`;
return [
`.innerStyle-oty7sd {
${innerStyle.css}
}`,
`.outerStyle-mvwhqz {
${outerStyle.css}
}`
];
