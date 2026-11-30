// @ts-nocheck
import { css, extraClass, style } from "@style-this/core";
import "virtual:style-this:/entry.tsx.css";
const dark = true;
// nested `css` templates are class names in the outer template
export const direct = "direct-jkxm38";
export const conditional = "conditional-3k163k";
export const arrow = "arrow-1i7cpm";
export const multiLevel = "multiLevel-6no9a3";
const hover = undefined;
export const mixin = "mixin-3cxmv0";
// function locals are renamed in the nested and `style` templates
function local() {
	const color = "olive";
	const tint = undefined;
	return "__styleThis_5-4dmvst";
}
export const fromFunction = local();
function withDefault(className = "__styleThis_3-fst6n8") {
	return className;
}
export const fromDefault = withDefault();
// and in destructuring defaults, which can reference locals
const { patternDefault = "__styleThis_2-jwhmbc" }: {
	patternDefault?: string;
} = {};
function localPattern() {
	const color = "tan";
	const [tone = color] = [];
	return "__styleThis_1-ez4tqj";
}
export const fromPattern = localPattern();
