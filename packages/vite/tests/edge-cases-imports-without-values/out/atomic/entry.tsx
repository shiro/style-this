// @ts-nocheck
import { css } from "@style-this/core";
// not `import type`, the file has no values to import
import Size, { Theme } from "./types";
import * as types from "./types";
import * as _styleThisClasses from "virtual:style-this:./entry.tsx.style-this.js";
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
export const box = _styleThisClasses.box;
