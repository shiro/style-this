// /packages/vite/tests/correctness-1/a.tsx (/packages/vite/tests/correctness-1/entry.tsx): {"M", "__global__export__", "__styleThis_1", "__styleThis_2", "css", "foo"}
"use strict";
let foo = new String("foo-l6j05a");
foo.css = `color: white;`;
let __styleThis_1 = new String("__styleThis_1-gp6rwx");
__styleThis_1.css = `color: green;`;
class M {
	static foo() {
		return __styleThis_1;
	}
}
let __global__export__ = M;
let __styleThis_2 = new String("__styleThis_2-wduf4d");
__styleThis_2.css = `color: hotpink;`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/correctness-1/a.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/correctness-1/a.tsx"] ?? {}), __global__export__,foo};

// /packages/vite/tests/correctness-1/entry.tsx: {"Size", "Sized", "__styleThis_1", "__styleThis_10", "__styleThis_11", "__styleThis_12", "__styleThis_13", "__styleThis_14", "__styleThis_15", "__styleThis_16", "__styleThis_17", "__styleThis_18", "__styleThis_2", "__styleThis_3", "__styleThis_4", "__styleThis_5", "__styleThis_6", "__styleThis_7", "__styleThis_8", "__styleThis_9", "a", "a1", "accent", "b", "card", "carded", "color", "comp", "css", "fibbed", "gapped", "margined", "mib", "mutate", "named", "redeclared", "s2", "sized", "spaced", "spacedOut", "spacing", "st", "style", "theme", "themed", "undefined", "unrelated"}
"use strict";
const mib = __styleThis_value_cache_ggghhhii["/packages/vite/tests/correctness-1/a.tsx"]["__global__export__"];
const a = __styleThis_value_cache_ggghhhii["/packages/vite/tests/correctness-1/a.tsx"];
globalThis.Object.defineProperty(__styleThis_var_accent_2, "name", { value: "accent" });
globalThis.Object.defineProperty(__styleThis_var_gap_14, "name", { value: "gap" });
var __styleThis_var_gap_34 = 2;
let __styleThis_18 = new String("__styleThis_18-d2zcti");
__styleThis_18.css = `padding: ${__styleThis_interpolation(__styleThis_var_gap_34)}px;`;
function spaced() {
	if (true) {
		var gap = __styleThis_var_gap_34;
	}
	return __styleThis_18;
}
let __styleThis_17 = new String("__styleThis_17-2vsdiv");
var __styleThis_var_gap_32 = 4;
__styleThis_17.css = `margin: ${__styleThis_interpolation(__styleThis_var_gap_32)}px;`;
function margined() {
	const margin = () => __styleThis_17;
	if (true) {
		var gap = __styleThis_var_gap_32;
	}
	return margin();
}
let __styleThis_var_gap_30 = 3;
let __styleThis_16 = new String("__styleThis_16-zkh2nk");
__styleThis_16.css = `margin: ${__styleThis_interpolation(__styleThis_var_gap_30)}px;`;
let __styleThis_var_margin_31 = { margin: () => __styleThis_16 }.margin;
let __styleThis_15 = new String("__styleThis_15-7s1mr4");
__styleThis_15.css = `${__styleThis_interpolation(__styleThis_var_margin_31().css)} gap: ${__styleThis_interpolation(__styleThis_var_gap_30)}px;`;
function gapped() {
	const margin = __styleThis_var_margin_31;
	const gap = __styleThis_var_gap_30;
	return __styleThis_15;
}
var __styleThis_var_gap_29 = 5;
var __styleThis_var_gap_29 = 6;
let __styleThis_14 = new String("__styleThis_14-sdiv41");
__styleThis_14.css = `row-gap: ${__styleThis_interpolation(__styleThis_var_gap_29)}px;`;
function redeclared() {
	var gap = __styleThis_var_gap_29;
	if (true) {
		var gap = __styleThis_var_gap_29;
	}
	return __styleThis_14;
}
let spacedOut = new String("spacedOut-xq3wdq");
spacedOut.css = `${__styleThis_interpolation(spaced().css)}
  ${__styleThis_interpolation(margined().css)}
  ${__styleThis_interpolation(gapped().css)}
  ${__styleThis_interpolation(redeclared().css)}`;
let __styleThis_11 = new String("__styleThis_11-o96r4h");
let __styleThis_var_fib_18 = function fib() {
	return __styleThis_11;
};
__styleThis_11.css = `width: ${__styleThis_interpolation(typeof __styleThis_var_fib_18 === "function" ? 10 : 0)}px;`;
let fibbed = __styleThis_var_fib_18;
let __styleThis_10 = new String("__styleThis_10-zkhm3g");
let __styleThis_var_Inner_17 = class Inner {
	static size = 3;
	static height = __styleThis_10;
};
__styleThis_10.css = `height: ${__styleThis_interpolation(__styleThis_var_Inner_17.size)}px;`;
let Sized = __styleThis_var_Inner_17;
let named = new String("named-a381mv");
named.css = `${__styleThis_interpolation(fibbed().css)}
  ${__styleThis_interpolation(Sized.height.css)}`;
let mutate = (v) => v;
let __styleThis_8 = new String("__styleThis_8-1i78lu");
__styleThis_8.css = `background: black;`;
let __styleThis_var_a2_12 = { a2: () => {
	const a3 = () => {
		return __styleThis_8;
	};
	return a3();
} }.a2;
let __styleThis_var_wi_11 = __styleThis_var_a2_12();
let __styleThis_var_m_10 = new String("m-olmb8t");
__styleThis_var_m_10.css = `${__styleThis_interpolation(__styleThis_var_wi_11)}`;
let a1 = () => {
	const a2 = __styleThis_var_a2_12;
	const wi = __styleThis_var_wi_11;
	const m = __styleThis_var_m_10;
	return wi;
};
let b = new String("b-rcdyrk");
b.css = `${__styleThis_interpolation(a1())}`;
let __styleThis_6 = new String("__styleThis_6-no9e3s");
__styleThis_6.css = `@media (max-width: 500px) {
      background: blue;
    }`;
let __styleThis_7 = new String("__styleThis_7-ghy34l");
__styleThis_7.css = `background: blue;`;
let __styleThis_var_c_9 = { c: () => __styleThis_7 }.c;
let __styleThis_var_s1_8 = new String("s1-7o5eb8");
__styleThis_var_s1_8.css = `${__styleThis_interpolation(__styleThis_var_c_9().css)}`;
let comp = () => {
	("foob");
	const b = () => {
		const c = __styleThis_var_c_9;
		const s1 = __styleThis_var_s1_8;
	};
	mutate(b);
	return __styleThis_6;
};
let __styleThis_expression_6 = { color: "blue" };
let { color } = __styleThis_expression_6;
let st = `color: ${__styleThis_interpolation(color)};
  ${__styleThis_interpolation(mib.foo().css)}`;
let s2 = new String("s2-ibwxer");
s2.css = `${__styleThis_interpolation(st)}
  ${__styleThis_interpolation(comp().css)}`;
let __styleThis_5 = new String("__styleThis_5-stinkp");
class Size {
	static base = 2;
	static gap() {
		const gap = __styleThis_var_gap_5;
		return __styleThis_5;
	}
}
let __styleThis_var_gap_5 = Size.base * 2;
__styleThis_5.css = `gap: ${__styleThis_interpolation(__styleThis_var_gap_5)}px;`;
let __styleThis_4 = new String("spacing-margin-zwper0");
let spacing = {
	base: 3,
	margin() {
		const margin = __styleThis_var_margin_4;
		return __styleThis_4;
	}
};
let __styleThis_var_margin_4 = spacing.base * 2;
__styleThis_4.css = `margin: ${__styleThis_interpolation(__styleThis_var_margin_4)}px;`;
let sized = new String("sized-abwhir");
sized.css = `${__styleThis_interpolation(Size.gap().css)}
  ${__styleThis_interpolation(spacing.margin().css)}`;
let __styleThis_3 = new String("__styleThis_3-9ib41m");
__styleThis_3.css = `color: blue;`;
function accent() {
	return __styleThis_3;
}
let __styleThis_var_enabled_3 = true;
let __styleThis_2 = new String("__styleThis_2-aj4l6b");
__styleThis_2.css = `color: red;`;
function __styleThis_var_accent_2() {
	return __styleThis_var_enabled_3 ? __styleThis_2 : undefined;
}
let __styleThis_var_link_1 = new String("link-irk5mb");
__styleThis_var_link_1.css = `${__styleThis_interpolation(__styleThis_var_accent_2().css)}`;
function theme() {
	const enabled = __styleThis_var_enabled_3;
	function accent() {
		return enabled ? __styleThis_2 : undefined;
	}
	const link = __styleThis_var_link_1;
	return accent();
}
let themed = new String("themed-gta3sx");
themed.css = `${__styleThis_interpolation(theme().css)}
  ${__styleThis_interpolation(accent().css)}`;
let __styleThis_1 = new String("__styleThis_1-q74xyr");
__styleThis_1.css = `padding: 2px;`;
function card({ padding = __styleThis_1 } = {}) {
	return padding;
}
let carded = new String("carded-3ctqjk");
carded.css = `${__styleThis_interpolation(card().css)}`;
let unrelated = new String("unrelated-5y7cxe");
unrelated.css = `background: none;
  ${__styleThis_interpolation(a.foo.css)}`;
function __styleThis_var_gap_14() {
	return 4;
}
let __styleThis_9 = new String("__styleThis_9-9ubgdi");
__styleThis_9.css = `gap: ${__styleThis_interpolation(__styleThis_var_gap_14())}px;`;
let __styleThis_var_countdown_20 = function count(n) {
	return n > 1 ? count(n - 1) : n;
};
let __styleThis_var_Doubled_19 = class Count {
	static size = 2;
	static double() {
		return Count.size * 2;
	}
};
let __styleThis_12 = new String("__styleThis_12-qnolav");
__styleThis_12.css = `margin: ${__styleThis_interpolation(__styleThis_var_countdown_20(3))}px ${__styleThis_interpolation(__styleThis_var_Doubled_19.double())}px;`;
let __styleThis_var_size_25 = 4;
let __styleThis_var_double_26 = { double: () => __styleThis_var_size_25 * 2 }.double;
let __styleThis_var_unit_24 = (() => {
	class Unit {
		static px = "px";
	}
	try {
		throw Unit.px;
	} catch (error) {
		return error;
	}
})();
let __styleThis_13 = new String("__styleThis_13-o5mnsl");
__styleThis_13.css = `margin: ${__styleThis_interpolation(__styleThis_var_double_26())}${__styleThis_interpolation(__styleThis_var_unit_24)};`;
return [
`.__styleThis_18-d2zcti {
${__styleThis_18.css}
}`,
`.__styleThis_17-2vsdiv {
${__styleThis_17.css}
}`,
`.__styleThis_16-zkh2nk {
${__styleThis_16.css}
}`,
`.__styleThis_15-7s1mr4 {
${__styleThis_15.css}
}`,
`.__styleThis_14-sdiv41 {
${__styleThis_14.css}
}`,
`.spacedOut-xq3wdq {
${spacedOut.css}
}`,
`.__styleThis_13-o5mnsl {
${__styleThis_13.css}
}`,
`.__styleThis_12-qnolav {
${__styleThis_12.css}
}`,
`.__styleThis_11-o96r4h {
${__styleThis_11.css}
}`,
`.__styleThis_10-zkhm3g {
${__styleThis_10.css}
}`,
`.named-a381mv {
${named.css}
}`,
`.__styleThis_9-9ubgdi {
${__styleThis_9.css}
}`,
`.__styleThis_8-1i78lu {
${__styleThis_8.css}
}`,
`.m-olmb8t {
${__styleThis_var_m_10.css}
}`,
`.b-rcdyrk {
${b.css}
}`,
`.__styleThis_7-ghy34l {
${__styleThis_7.css}
}`,
`.s1-7o5eb8 {
${__styleThis_var_s1_8.css}
}`,
`.__styleThis_6-no9e3s {
${__styleThis_6.css}
}`,
`.s2-ibwxer {
${s2.css}
}`,
`.__styleThis_5-stinkp {
${__styleThis_5.css}
}`,
`.spacing-margin-zwper0 {
${__styleThis_4.css}
}`,
`.sized-abwhir {
${sized.css}
}`,
`.__styleThis_3-9ib41m {
${__styleThis_3.css}
}`,
`.__styleThis_2-aj4l6b {
${__styleThis_2.css}
}`,
`.link-irk5mb {
${__styleThis_var_link_1.css}
}`,
`.themed-gta3sx {
${themed.css}
}`,
`.__styleThis_1-q74xyr {
${__styleThis_1.css}
}`,
`.carded-3ctqjk {
${carded.css}
}`,
`.unrelated-5y7cxe {
${unrelated.css}
}`
];
