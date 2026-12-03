// {
//   "version": 3,
//   "file": "/packages/vite/tests/edge-cases-imports-without-values/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/edge-cases-imports-without-values/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css } from \"@style-this/core\";\n// not `import type`, the file has no values to import\nimport Size, { Theme } from \"./types\";\nimport * as types from \"./types\";\n\n// types aren't evaluated, so neither the imports nor the values they name are needed\nconst onlyInTypes = { value: 1 };\n\nconst pick = (theme: Theme): Theme[\"color\"] => theme.color;\nfunction scale<T extends Size>(size: T) {\n  return size.value * 2;\n}\nconst fallback = { color: \"blue\" } satisfies Theme;\n\nclass Box implements Size {\n  value: typeof onlyInTypes.value = 3;\n}\n\nclass OnlyInAmbient {}\ndeclare class Ambient extends OnlyInAmbient {}\n\n// ambient declarations don't shadow the outer values at runtime\nconst fn = 1;\nconst value = 2;\nconst kind = 3;\nconst space = 4;\nconst cls = 5;\nnamespace Shadows {\n  declare function fn(): void;\n  declare const value: number;\n  declare enum kind {}\n  declare namespace space {}\n  declare class cls {}\n  export const sum = () => fn + value + kind + space + cls;\n  export const inner = css`order: ${fn + value + kind + space + cls};`;\n}\n\nexport const box = css`\n  color: ${pick({ color: \"red\" } as Theme)};\n  background: ${fallback.color};\n  width: ${scale<Size>({ value: 4 })}px;\n  height: ${new Box().value}px;\n  z-index: ${Object.keys(types).length};\n  order: ${typeof Ambient};\n  flex-grow: ${Shadows.sum()};\n`;\n"
//   ],
//   "names": [],
//   "mappings": "AAkCuB;;;AAGJ"
// }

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
