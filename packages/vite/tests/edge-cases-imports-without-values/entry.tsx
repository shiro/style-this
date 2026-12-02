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

export const box = css`
  color: ${pick({ color: "red" } as Theme)};
  background: ${fallback.color};
  width: ${scale<Size>({ value: 4 })}px;
  height: ${new Box().value}px;
  z-index: ${Object.keys(types).length};
  order: ${typeof Ambient};
`;
