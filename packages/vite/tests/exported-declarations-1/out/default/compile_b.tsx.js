// /packages/vite/tests/exported-declarations-1/b.tsx (/packages/vite/tests/exported-declarations-1/entry.tsx): {"Badge", "Inner", "InnerSizes", "Object", "Palette", "Sizes", "Theme", "Weight", "__global__export__", "__styleThis_1", "__styleThis_2", "__styleThis_3", "__styleThis_4", "accent", "border", "borderStyle", "css", "decoration", "focus", "getLink", "grid", "outline", "underline", "weight"}
"use strict";
let __styleThis_4 = new String("__styleThis_4-in0x67");
let accent = "blue";
let borderStyle = "solid";
let border = `1px ${borderStyle} ${accent}`;
let decoration = "none";
let __styleThis_3 = new String("__styleThis_3-lq7gp6");
__styleThis_3.css = `outline: none;`;
function focus() {
	return __styleThis_3;
}
__styleThis_4.css = `text-decoration: ${__styleThis_interpolation(underline(false))};
    border-bottom: ${__styleThis_interpolation(border)};
    ${__styleThis_interpolation(focus().css)}`;
function getLink() {
	return __styleThis_4;
}
function underline(enabled) {
	return enabled ? "underline" : decoration;
}
let outline = accent;
let __styleThis_2 = new String("__styleThis_2-fkp63g");
__styleThis_2.css = `color: ${__styleThis_interpolation(accent)};
    outline-color: ${__styleThis_interpolation(outline)};
    text-decoration: ${__styleThis_interpolation(underline(true))};`;
class Theme {
	static accent = __styleThis_2;
}
let __styleThis_expression_9 = { weight: "bold" };
let { weight } = __styleThis_expression_9;
let __styleThis_var_gap_7 = "2px";
let __styleThis_var_Inner_6;
(function(__styleThis_var_Inner_7) {
	const gap = __styleThis_var_Inner_7.gap = "3px";
})(__styleThis_var_Inner_6 || (__styleThis_var_Inner_6 = {}));
let __styleThis_var_Unit_5 = class Unit {
	static gap = "4px";
};
let __styleThis_var_Nested_4 = __styleThis_var_Inner_6;
let __styleThis_var_members_3 = [__styleThis_var_Nested_4, __styleThis_var_Unit_5];
let __styleThis_var_card_2 = new String("card-7styr4");
__styleThis_var_card_2.css = `gap: ${__styleThis_interpolation(__styleThis_var_gap_7)};
    padding: ${__styleThis_interpolation(__styleThis_var_Nested_4.gap)};
    margin: ${__styleThis_interpolation(__styleThis_var_members_3[1].gap)};`;
let Sizes;
(function(_Sizes) {
	const gap = _Sizes.gap = __styleThis_var_gap_7;
	var Inner = _Sizes.Inner = __styleThis_var_Inner_6;
	var Unit = _Sizes.Unit = __styleThis_var_Unit_5;
	const members = _Sizes.members = __styleThis_var_members_3;
	const card = _Sizes.card = __styleThis_var_card_2;
})(Sizes || (Sizes = {}));
var Weight = /* @__PURE__ */ function(Weight) {
	Weight["Bold"] = "bold";
	Weight["Strong"] = "bold";
	return Weight;
}(Weight || {});
function Badge() {
	return "badge";
}
(function(_Badge) {
	const color = _Badge.color = "olive";
})(Badge || (Badge = {}));
let Inner = Sizes.Inner;
let InnerSizes = Sizes.Inner;
let grid = new String("grid-9erkd2");
grid.css = `gap: ${__styleThis_interpolation(Sizes.gap)};
  padding: ${__styleThis_interpolation(Inner.gap)};
  font-weight: ${__styleThis_interpolation(Weight.Bold)};
  --weights: ${__styleThis_interpolation(Object.keys(Weight).join(" "))};
  color: ${__styleThis_interpolation(Badge.color)};
  --same-members: ${__styleThis_interpolation(Sizes.members[0] === Sizes.Inner && Sizes.members[1] === Sizes.Unit)};`;
let __styleThis_1 = new String("__styleThis_1-hi3g5a");
class Palette {
	static primary = "teal";
	static accent = __styleThis_1;
}
__styleThis_1.css = `color: ${__styleThis_interpolation(Palette.primary)};`;
let __global__export__ = Palette;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"] ?? {}), Badge,InnerSizes,Sizes,Theme,Weight,__global__export__,getLink,weight};

// /packages/vite/tests/exported-declarations-1/b.tsx: {"Badge", "Inner", "Object", "Palette", "Sizes", "Weight", "__styleThis_1", "__styleThis_2", "__styleThis_3", "__styleThis_4", "accent", "border", "borderStyle", "css", "decoration", "focus", "grid", "outline", "underline"}
"use strict";
function underline(enabled) {
	return enabled ? "underline" : decoration;
}
let accent = "blue";
let outline = accent;
let __styleThis_var_gap_7 = "2px";
let __styleThis_var_Inner_6;
(function(__styleThis_var_Inner_7) {
	const gap = __styleThis_var_Inner_7.gap = "3px";
})(__styleThis_var_Inner_6 || (__styleThis_var_Inner_6 = {}));
let __styleThis_var_Unit_5 = class Unit {
	static gap = "4px";
};
let __styleThis_var_Nested_4 = __styleThis_var_Inner_6;
let __styleThis_var_members_3 = [__styleThis_var_Nested_4, __styleThis_var_Unit_5];
let __styleThis_var_card_2 = new String("card-7styr4");
__styleThis_var_card_2.css = `gap: ${__styleThis_interpolation(__styleThis_var_gap_7)};
    padding: ${__styleThis_interpolation(__styleThis_var_Nested_4.gap)};
    margin: ${__styleThis_interpolation(__styleThis_var_members_3[1].gap)};`;
let Sizes = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Sizes"];
let Weight = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Weight"];
var Badge = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Badge"];
var Badge = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Badge"];
let Inner = Sizes.Inner;
let grid = new String("grid-9erkd2");
grid.css = `gap: ${__styleThis_interpolation(Sizes.gap)};
  padding: ${__styleThis_interpolation(Inner.gap)};
  font-weight: ${__styleThis_interpolation(Weight.Bold)};
  --weights: ${__styleThis_interpolation(Object.keys(Weight).join(" "))};
  color: ${__styleThis_interpolation(Badge.color)};
  --same-members: ${__styleThis_interpolation(Sizes.members[0] === Sizes.Inner && Sizes.members[1] === Sizes.Unit)};`;
let __styleThis_1 = new String("__styleThis_1-hi3g5a");
class Palette {
	static primary = "teal";
	static accent = __styleThis_1;
}
__styleThis_1.css = `color: ${__styleThis_interpolation(Palette.primary)};`;
let __styleThis_2 = new String("__styleThis_2-fkp63g");
let decoration = "none";
__styleThis_2.css = `color: ${__styleThis_interpolation(accent)};
    outline-color: ${__styleThis_interpolation(outline)};
    text-decoration: ${__styleThis_interpolation(underline(true))};`;
let __styleThis_4 = new String("__styleThis_4-in0x67");
let borderStyle = "solid";
let border = `1px ${borderStyle} ${accent}`;
let __styleThis_3 = new String("__styleThis_3-lq7gp6");
__styleThis_3.css = `outline: none;`;
function focus() {
	return __styleThis_3;
}
__styleThis_4.css = `text-decoration: ${__styleThis_interpolation(underline(false))};
    border-bottom: ${__styleThis_interpolation(border)};
    ${__styleThis_interpolation(focus().css)}`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"] ?? {}), Badge,Sizes,Weight};return [
`.__styleThis_4-in0x67 {
${__styleThis_4.css}
}`,
`.__styleThis_3-lq7gp6 {
${__styleThis_3.css}
}`,
`.__styleThis_2-fkp63g {
${__styleThis_2.css}
}`,
`.card-7styr4 {
${__styleThis_var_card_2.css}
}`,
`.grid-9erkd2 {
${grid.css}
}`,
`.__styleThis_1-hi3g5a {
${__styleThis_1.css}
}`
];


// /packages/vite/tests/exported-declarations-1/c.tsx (/packages/vite/tests/exported-declarations-1/entry.tsx): {"__global__export__", "rounded"}
"use strict";
function rounded() {
	return "rounded";
}
let __global__export__ = rounded;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/c.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/c.tsx"] ?? {}), __global__export__};

// /packages/vite/tests/exported-declarations-1/entry.tsx: {"Badge", "InnerSizes", "Page", "Palette", "Sizes", "Theme", "Weight", "__styleThis_1", "__styleThis_2", "__styleThis_3", "b", "color", "css", "getLink", "nav", "page", "rounded", "weight"}
"use strict";
const Palette = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["__global__export__"];
const Badge = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Badge"];
const getLink = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["getLink"];
const Sizes = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Sizes"];
const Theme = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Theme"];
const weight = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["weight"];
const Weight = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"]["Weight"];
const b = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/b.tsx"];
const rounded = __styleThis_value_cache_ggghhhii["/packages/vite/tests/exported-declarations-1/c.tsx"]["__global__export__"];
let InnerSizes = b.InnerSizes;
let color = "red";
let nav = new String("nav-4h6fk9");
nav.css = `.${__styleThis_interpolation(getLink())}, .${__styleThis_interpolation(Theme.accent)} {
    font-weight: ${__styleThis_interpolation(weight)};
  }`;
let page = new String("page-4xyb4t");
let __styleThis_1 = new String("__styleThis_1-t6jshu");
__styleThis_1.css = `display: flex;`;
function Page() {
	return __styleThis_1;
}
page.css = `.${__styleThis_interpolation(Page())} > .${__styleThis_interpolation(Palette.accent)}, .${__styleThis_interpolation(rounded())}, .${__styleThis_interpolation(Sizes.card)} {
    gap: ${__styleThis_interpolation(Sizes.gap)};
    font-weight: ${__styleThis_interpolation(Weight.Bold)};
    color: ${__styleThis_interpolation(Badge.color)};
    padding: ${__styleThis_interpolation(InnerSizes.gap)};
  }`;
let __styleThis_var_button_1 = new String("button-lajgtq");
__styleThis_var_button_1.css = `color: ${__styleThis_interpolation(color)};`;
let __styleThis_3 = new String("__styleThis_3-avo1ib");
__styleThis_3.css = `margin: 8px;`;
let __styleThis_2 = new String("__styleThis_2-nwt6zk");
__styleThis_2.css = `padding: 4px;`;
return [
`.nav-4h6fk9 {
${nav.css}
}`,
`.page-4xyb4t {
${page.css}
}`,
`.button-lajgtq {
${__styleThis_var_button_1.css}
}`,
`.__styleThis_3-avo1ib {
${__styleThis_3.css}
}`,
`.__styleThis_2-nwt6zk {
${__styleThis_2.css}
}`,
`.__styleThis_1-t6jshu {
${__styleThis_1.css}
}`
];
