// /packages/vite/tests/edge-cases-imports-without-values/entry.tsx: {"Ambient", "Box", "Object", "box", "css", "fallback", "pick", "scale", "types"}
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
let box = new String("box-63wxif");
box.css = `color: ${pick({ color: "red" })};
  background: ${fallback.color};
  width: ${scale({ value: 4 })}px;
  height: ${new Box().value}px;
  z-index: ${Object.keys(types).length};
  order: ${typeof Ambient};`;
return [
`.box-63wxif {
${box.css}
}`
];


// /packages/vite/tests/edge-cases-imports-without-values/types.ts (/packages/vite/tests/edge-cases-imports-without-values/entry.tsx): {"__global__export__", "__star__"}
"use strict";

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/edge-cases-imports-without-values/types.ts"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/edge-cases-imports-without-values/types.ts"] ?? {}), };