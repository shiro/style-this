// /packages/vite/tests/styled-components-solid-1/button.tsx (/packages/vite/tests/styled-components-solid-1/entry.tsx): {"Button", "__styleThis__css", "__styleThis__mergeStyles"}
"use strict";
let { joinStyles: __styleThis__mergeStyles } = require("/packages/core/dist/index.mjs");
let __styleThis_var_Button_2 = new String("Button-ebwhi3");
__styleThis_var_Button_2.css = `color: red;`;
let Button = __styleThis_var_Button_2;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/button.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/button.tsx"] ?? {}), Button};

// /packages/vite/tests/styled-components-solid-1/entry.tsx: {"Button", "LowercaseBase", "TemplateTag", "__styleThis__css", "__styleThis__mergeStyles", "card", "composed", "css", "makeChip", "unrelated"}
"use strict";
var _reactJsxRuntime = require("react/jsx-runtime");
let { joinStyles: __styleThis__mergeStyles } = require("/packages/core/dist/index.mjs");
const Button = __styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/button.tsx"]["Button"];
let __styleThis_var_component_0_22 = new String("component_0-kdmfwx");
__styleThis_var_component_0_22.css = `color: ${"var(--var1-eb8x63)"};`;
let unrelated = new String("unrelated-ox634h");
unrelated.css = `background: none;`;
let card = (p) => /* @__PURE__ */ _reactJsxRuntime.jsx("div", { class: p.class });
let __styleThis_var_LowercaseBase_14 = new String("LowercaseBase-xavwp2");
__styleThis_var_LowercaseBase_14.css = `color: red;`;
let LowercaseBase = __styleThis_var_LowercaseBase_14;
let __styleThis_var_TemplateTag_9 = new String("TemplateTag-fs5q7g");
__styleThis_var_TemplateTag_9.css = `color: blue;`;
let TemplateTag = __styleThis_var_TemplateTag_9;
let __styleThis_var_makeChip_2 = new String("makeChip-3slijs");
__styleThis_var_makeChip_2.css = `color: purple;`;
let makeChip = () => __styleThis_var_makeChip_2;
let composed = new String("composed-96jgdy");
composed.css = `.${Button}, .${TemplateTag} {
    margin: 0;
  }
  ${Button.css}
  ${TemplateTag.css}
  ${LowercaseBase.css}
  ${makeChip().css}`;
let __styleThis_var__GlobalBar_4 = new String("_GlobalBar-052fkl");
__styleThis_var__GlobalBar_4.css = `color: green;`;
let __styleThis_var_StyleFunctions_6 = new String("StyleFunctions-p2r0he");
__styleThis_var_StyleFunctions_6.css = `width: ${"var(--var1-7g9y7o)"}px;
  height: ${"var(--var2-tabwt2)"}px;
  margin: ${"var(--var3-od23od)"}px;
  padding: ${"var(--var4-m7412v)"}px;`;
let __styleThis_var_ComputedBase_11 = new String("ComputedBase-o5uj8x");
__styleThis_var_ComputedBase_11.css = `color: ${"var(--var1-xu3sdu)"};`;
let __styleThis_var_Panel_17 = new String("Panel-r81ubc");
__styleThis_var_Panel_17.css = `border-color: ${"var(--var1-i7wlu7)"};`;
let __styleThis_var_Link_19 = new String("Link-s9abk5");
__styleThis_var_Link_19.css = `font-size: ${"var(--var1-8dybk9)"}px;`;
let __styleThis_var_ui_25 = new String("ui-3k1an4");
__styleThis_var_ui_25.css = `color: ${"var(--var1-xazw1e)"};
  `;
let __styleThis_var_FancyButton_28 = new String("FancyButton-m74lmb");
__styleThis_var_FancyButton_28.css = `background: none;
  border: 1px solid blue;
  border-radius: 2px;
  padding: ${"var(--var1-q3ctyv)"}px;
  gap: ${"var(--var2-pino9q)"}px;`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/entry.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/entry.tsx"] ?? {}), LowercaseBase,TemplateTag};return [
`.FancyButton-m74lmb {
${__styleThis_var_FancyButton_28.css}
}`,
`.ui-3k1an4 {
${__styleThis_var_ui_25.css}
}`,
`.component_0-kdmfwx {
${__styleThis_var_component_0_22.css}
}`,
`.unrelated-ox634h {
${unrelated.css}
}`,
`.Link-s9abk5 {
${__styleThis_var_Link_19.css}
}`,
`.Panel-r81ubc {
${__styleThis_var_Panel_17.css}
}`,
`.LowercaseBase-xavwp2 {
${__styleThis_var_LowercaseBase_14.css}
}`,
`.ComputedBase-o5uj8x {
${__styleThis_var_ComputedBase_11.css}
}`,
`.TemplateTag-fs5q7g {
${__styleThis_var_TemplateTag_9.css}
}`,
`.StyleFunctions-p2r0he {
${__styleThis_var_StyleFunctions_6.css}
}`,
`._GlobalBar-052fkl {
${__styleThis_var__GlobalBar_4.css}
}`,
`.makeChip-3slijs {
${__styleThis_var_makeChip_2.css}
}`,
`.composed-96jgdy {
${composed.css}
}`
];
