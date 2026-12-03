// /packages/vite/tests/styled-components-solid-aliased-imports/entry.tsx: {"Base", "NsBase", "__styleThis__css", "cx"}
"use strict";
let NsBase = new String("NsBase-56jct6");
NsBase.css = `color: red;`;
let Base = new String("Base-7open0");
Base.css = `color: blue;`;
let __styleThis_var_FancyButton_2 = new String("FancyButton-e781ej");
__styleThis_var_FancyButton_2.css = `background: none;`;
let __styleThis_var_NsButton_4 = new String("NsButton-pmrsly");
__styleThis_var_NsButton_4.css = `margin: 0;`;
return [
`.NsBase-56jct6 {
${NsBase.css}
}`,
`.NsButton-pmrsly {
${__styleThis_var_NsButton_4.css}
}`,
`.Base-7open0 {
${Base.css}
}`,
`.FancyButton-e781ej {
${__styleThis_var_FancyButton_2.css}
}`
];
