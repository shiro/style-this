// /packages/vite/tests/edge-cases-unclosed-css-scss/entry.tsx: {"comments", "css", "interpolation", "unclosed"}
"use strict";
let comments = new String("comments-dyn416");
comments.css = `// todo (later
  color: red;
  // }
  &:hover {
    // don't [
    color: blue;
  }`;
let interpolation = new String("interpolation-klyjop");
interpolation.css = `$gap: 4px;
  margin: #{$gap};
  width: calc(100% - #{$gap});`;
let unclosed = new String("unclosed-r8hq78");
unclosed.css = `&:hover {
    color: green;`;
return [
`.comments-dyn416 {
${comments.css}
}`,
`.interpolation-klyjop {
${interpolation.css}
}`,
`.unclosed-r8hq78 {
${unclosed.css}
}`
];
