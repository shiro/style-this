// {
//   "version": 3,
//   "file": "/packages/vite/tests/edge-cases-imports-without-values/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/edge-cases-imports-without-values/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css } from \"@style-this/core\";\n// not `import type`, the file has no values to import\nimport Size, { Theme } from \"./types\";\nimport * as types from \"./types\";\n\n// types aren't evaluated, so neither the imports nor the values they name are needed\nconst onlyInTypes = { value: 1 };\n\nconst pick = (theme: Theme): Theme[\"color\"] => theme.color;\nfunction scale<T extends Size>(size: T) {\n  return size.value * 2;\n}\nconst fallback = { color: \"blue\" } satisfies Theme;\n\nclass Box implements Size {\n  value: typeof onlyInTypes.value = 3;\n}\n\nclass OnlyInAmbient {}\ndeclare class Ambient extends OnlyInAmbient {}\n\nexport const box = css`\n  color: ${pick({ color: \"red\" } as Theme)};\n  background: ${fallback.color};\n  width: ${scale<Size>({ value: 4 })}px;\n  height: ${new Box().value}px;\n  z-index: ${Object.keys(types).length};\n  order: ${typeof Ambient};\n`;\n"
//   ],
//   "names": [],
//   "mappings": "AAqBmB"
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

export const box = css`
  color: ${pick({ color: "red" } as Theme)};
  background: ${fallback.color};
  width: ${scale<Size>({ value: 4 })}px;
  height: ${new Box().value}px;
  z-index: ${Object.keys(types).length};
  order: ${typeof Ambient};
`;
