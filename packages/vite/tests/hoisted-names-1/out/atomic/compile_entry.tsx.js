// /packages/vite/tests/hoisted-names-1/entry.tsx: {"css"}
"use strict";
globalThis.Object.defineProperty(__styleThis_var_accent_11, "name", { value: "accent" });
globalThis.Object.defineProperty(__styleThis_var_late_1, "name", { value: "late" });
function __styleThis_var_accent_11() {}
let __styleThis_var_Box_10 = class Box {};
let __styleThis_var_arrow_9 = { arrow: () => 1 }.arrow;
let __styleThis_var_anonymous_8 = { anonymous: function() {} }.anonymous;
let __styleThis_var_Anonymous_7 = { Anonymous: class {} }.Anonymous;
let __styleThis_var_named_6 = function inner() {
	return inner;
};
let __styleThis_var_NamedClass_5 = class Own {};
let __styleThis_var_asserted_4 = { asserted: (() => 1) }.asserted;
let __styleThis_expression_12 = {};
let { fallback: __styleThis_var_fallback_3 = { fallback: () => 1 }.fallback } = __styleThis_expression_12;
let __styleThis_var_card_2 = new String("card-6rgl2z");
function __styleThis_var_late_1() {}
__styleThis_var_card_2.css = `--declaration: ${__styleThis_interpolation(__styleThis_var_accent_11.name)};
    --class: ${__styleThis_interpolation(__styleThis_var_Box_10.name)};
    --arrow: ${__styleThis_interpolation(__styleThis_var_arrow_9.name)};
    --anonymous-function: ${__styleThis_interpolation(__styleThis_var_anonymous_8.name)};
    --anonymous-class: ${__styleThis_interpolation(__styleThis_var_Anonymous_7.name)};
    --named-function: ${__styleThis_interpolation(__styleThis_var_named_6.name)};
    --named-class: ${__styleThis_interpolation(__styleThis_var_NamedClass_5.name)};
    --asserted: ${__styleThis_interpolation(__styleThis_var_asserted_4.name)};
    --default: ${__styleThis_interpolation(__styleThis_var_fallback_3.name)};
    --read-before-declaration: ${__styleThis_interpolation(__styleThis_var_late_1.name)};`;
return {
"__styleThis_var_card_2": __styleThis_var_card_2.css
};
