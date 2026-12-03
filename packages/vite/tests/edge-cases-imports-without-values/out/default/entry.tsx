// @ts-nocheck
import { css } from "@style-this/core";
// not `import type`, the file has no values to import
import Size, { Theme } from "./types";
import * as types from "./types";
import "virtual:style-this:/entry.tsx.css";
// types aren't evaluated, so neither the imports nor the values they name are needed
const onlyInTypes = { value: 1 };
const pick = (theme: Theme): Theme["color"] => theme.color;
function scale<T extends Size,>(size: T) {
	return size.value * 2;
}
const fallback = { color: "blue" } satisfies Theme;
class Box implements Size {
	value: typeof onlyInTypes.value = 3;
}
class OnlyInAmbient {}
declare class Ambient extends OnlyInAmbient {}
// ambient declarations don't shadow the outer values at runtime
const fn = 1;
const value = 2;
const kind = 3;
const space = 4;
const cls = 5;
namespace Shadows {
	declare function fn(): void;
	declare const value: number;
	declare enum kind {}
	declare namespace space {}
	declare class cls {}
	export const sum = () => fn + value + kind + space + cls;
	export const inner = "inner-evsl2b";
}
export const box = "box-63wxif";
