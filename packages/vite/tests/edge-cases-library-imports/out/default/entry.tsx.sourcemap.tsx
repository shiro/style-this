// {
//   "version": 3,
//   "file": "/packages/vite/tests/edge-cases-library-imports/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/edge-cases-library-imports/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css, joinStyles } from \"@style-this/core\";\n// outside of the project's `node_modules`, like the workspace root's in monorepos\nimport { getNumber } from \"some_lib\";\n// CommonJS, the default export is `module.exports`\nimport cjs, { getSize } from \"cjs_lib\";\n\nconst a = css`\n  margin: ${getNumber()};\n`;\n\n// other core exports are evaluated\nconst b = css`\n  content: \"${joinStyles(\"x\", \"y\")}\";\n`;\n\nconst c = css`\n  content: \"${cjs.name}\";\n  width: ${getSize()}px;\n`;\n"
//   ],
//   "names": [],
//   "mappings": "AAMU;;;AAKA;;;AAIA"
// }

import { css, joinStyles } from "@style-this/core";
// outside of the project's `node_modules`, like the workspace root's in monorepos
import { getNumber } from "some_lib";
// CommonJS, the default export is `module.exports`
import cjs, { getSize } from "cjs_lib";

const a = css`
  margin: ${getNumber()};
`;

// other core exports are evaluated
const b = css`
  content: "${joinStyles("x", "y")}";
`;

const c = css`
  content: "${cjs.name}";
  width: ${getSize()}px;
`;
