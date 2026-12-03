import { css } from "@style-this/core";
// not `import type`, the file has no values to import
import Size, { Theme } from "./types";
import * as types from "./types";

// types aren't evaluated, so neither the imports nor the values they name are needed
const onlyInTypes = { value: 1 };

const pick = (theme: Theme): Theme["color"] => theme.color;
function scale<T extends Size>(size: T) {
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
  export const inner = css`order: ${fn + value + kind + space + cls};`;
}

export const box = css`
  color: ${pick({ color: "red" } as Theme)};
  background: ${fallback.color};
  width: ${scale<Size>({ value: 4 })}px;
  height: ${new Box().value}px;
  z-index: ${Object.keys(types).length};
  order: ${typeof Ambient};
  flex-grow: ${Shadows.sum()};
`;
