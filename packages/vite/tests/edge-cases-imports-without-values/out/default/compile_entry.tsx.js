// /packages/vite/tests/edge-cases-imports-without-values/entry.tsx: {"Ambient", "Box", "Object", "Shadows", "box", "cls", "css", "fallback", "fn", "kind", "pick", "scale", "space", "types", "value"}
"use strict";
const types = __styleThis_value_cache_ggghhhii["/packages/vite/tests/edge-cases-imports-without-values/types.ts"];
let pick = (theme) => theme.color;
function scale(size) {
	return size.value * 2;
}
let fallback = { color: "blue" };
class Box {
	value = 3;
}
let fn = 1;
let value = 2;
let kind = 3;
let space = 4;
let cls = 5;
let __styleThis_var_inner_1 = new String("inner-evsl2b");
__styleThis_var_inner_1.css = `order: ${__styleThis_interpolation(fn + value + kind + space + cls)};`;
let Shadows;
(function(_Shadows) {
	const sum = _Shadows.sum = () => fn + value + kind + space + cls;
	const inner = _Shadows.inner = __styleThis_var_inner_1;
})(Shadows || (Shadows = {}));
let box = new String("box-63wxif");
box.css = `color: ${__styleThis_interpolation(pick({ color: "red" }))};
  background: ${__styleThis_interpolation(fallback.color)};
  width: ${__styleThis_interpolation(scale({ value: 4 }))}px;
  height: ${__styleThis_interpolation(new Box().value)}px;
  z-index: ${__styleThis_interpolation(Object.keys(types).length)};
  order: ${__styleThis_interpolation(typeof Ambient)};
  flex-grow: ${__styleThis_interpolation(Shadows.sum())};`;
return [
`.inner-evsl2b {
${__styleThis_var_inner_1.css}
}`,
`.box-63wxif {
${box.css}
}`
];


// /packages/vite/tests/edge-cases-imports-without-values/types.ts (/packages/vite/tests/edge-cases-imports-without-values/entry.tsx): {"__global__export__", "__star__"}
"use strict";

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/edge-cases-imports-without-values/types.ts"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/edge-cases-imports-without-values/types.ts"] ?? {}), };