// /packages/vite/tests/styled-components-solid-1/button.tsx (/packages/vite/tests/styled-components-solid-1/entry.tsx): {"Button", "__styleThis__css"}
"use strict";
let __styleThis_var_Button_2 = new String("Button-ebwhi3");
__styleThis_var_Button_2.css = `color: red;`;
let Button = __styleThis_var_Button_2;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/button.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/button.tsx"] ?? {}), Button};

// /packages/vite/tests/styled-components-solid-1/entry.tsx: {"Button", "FancyButton", "LowercaseBase", "TemplateTag", "__styleThis__css", "composed", "css", "icon", "iconSized", "makeChip", "unrelated"}
"use strict";
const Button = __styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/button.tsx"]["Button"];
let icon = {
	Svg: () => /* @__PURE__ */ __styleThis_jsx.createElement("svg", null),
	size: 16
};
let iconSized = new String("iconSized-m74lmb");
iconSized.css = `width: ${__styleThis_interpolation(icon.size)}px;`;
let __styleThis_var_FancyButton_26 = new String("FancyButton-3k1an4");
__styleThis_var_FancyButton_26.css = `background: none;
  border: 1px solid blue;
  border-radius: 2px;
  padding: ${"var(--var1-q3ctyv)"}px;
  gap: ${"var(--var2-pino9q)"}px;`;
let FancyButton = __styleThis_var_FancyButton_26;
let __styleThis_var_component_0_20 = new String("component_0-ox634h");
__styleThis_var_component_0_20.css = `color: ${"var(--var1-eb8x63)"};`;
let unrelated = new String("unrelated-s9abk5");
unrelated.css = `background: none;`;
let __styleThis_var_LowercaseBase_12 = new String("LowercaseBase-o5uj8x");
__styleThis_var_LowercaseBase_12.css = `color: red;`;
let LowercaseBase = __styleThis_var_LowercaseBase_12;
let __styleThis_var_TemplateTag_7 = new String("TemplateTag-p2r0he");
__styleThis_var_TemplateTag_7.css = `color: blue;`;
let TemplateTag = __styleThis_var_TemplateTag_7;
let __styleThis_var_makeChip_2 = new String("makeChip-3slijs");
__styleThis_var_makeChip_2.css = `color: purple;`;
let makeChip = () => __styleThis_var_makeChip_2;
let composed = new String("composed-96jgdy");
composed.css = `.${__styleThis_interpolation(Button)}, .${__styleThis_interpolation(TemplateTag)} {
    margin: 0;
  }
  ${__styleThis_interpolation(Button.css)}
  ${__styleThis_interpolation(TemplateTag.css)}
  ${__styleThis_interpolation(LowercaseBase.css)}
  ${__styleThis_interpolation(makeChip().css)}
  ${__styleThis_interpolation(FancyButton.css)}`;
let __styleThis_var_StyleFunctions_4 = new String("StyleFunctions-052fkl");
__styleThis_var_StyleFunctions_4.css = `width: ${"var(--var1-7g9y7o)"}px;
  height: ${"var(--var2-tabwt2)"}px;
  margin: ${"var(--var3-od23od)"}px;
  padding: ${"var(--var4-m7412v)"}px;`;
let __styleThis_var_ComputedBase_9 = new String("ComputedBase-fs5q7g");
__styleThis_var_ComputedBase_9.css = `color: ${"var(--var1-xu3sdu)"};`;
let __styleThis_var_Panel_15 = new String("Panel-xavwp2");
__styleThis_var_Panel_15.css = `border-color: ${"var(--var1-i7wlu7)"};`;
let __styleThis_var_Link_17 = new String("Link-r81ubc");
__styleThis_var_Link_17.css = `font-size: ${"var(--var1-8dybk9)"}px;`;
let __styleThis_var_ui_Card_23 = new String("ui-Card-kdmfwx");
__styleThis_var_ui_Card_23.css = `color: ${"var(--var1-xazw1e)"};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/entry.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/styled-components-solid-1/entry.tsx"] ?? {}), FancyButton,LowercaseBase,TemplateTag};return {
"iconSized": iconSized.css,
"__styleThis_var_FancyButton_26": __styleThis_var_FancyButton_26.css,
"__styleThis_var_ui_Card_23": __styleThis_var_ui_Card_23.css,
"__styleThis_var_component_0_20": __styleThis_var_component_0_20.css,
"unrelated": unrelated.css,
"__styleThis_var_Link_17": __styleThis_var_Link_17.css,
"__styleThis_var_Panel_15": __styleThis_var_Panel_15.css,
"__styleThis_var_LowercaseBase_12": __styleThis_var_LowercaseBase_12.css,
"__styleThis_var_ComputedBase_9": __styleThis_var_ComputedBase_9.css,
"__styleThis_var_TemplateTag_7": __styleThis_var_TemplateTag_7.css,
"__styleThis_var_StyleFunctions_4": __styleThis_var_StyleFunctions_4.css,
"__styleThis_var_makeChip_2": __styleThis_var_makeChip_2.css,
"composed": composed.css
};
