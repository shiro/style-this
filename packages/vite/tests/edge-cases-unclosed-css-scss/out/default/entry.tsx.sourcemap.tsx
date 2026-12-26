// {
//   "version": 3,
//   "file": "/packages/vite/tests/edge-cases-unclosed-css-scss/entry.tsx.scss",
//   "sources": [
//     "/packages/vite/tests/edge-cases-unclosed-css-scss/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css } from \"@style-this/core\";\n\n// `cssExtension: \"scss\"`: preprocessor syntax is emitted as written, `//` comments aren't CSS\nconst comments = css`\n  // todo (later\n  color: red;\n  // }\n  &:hover {\n    // don't [\n    color: blue;\n  }\n`;\n\nconst interpolation = css`\n  $gap: 4px;\n  margin: #{$gap};\n  width: calc(100% - #{$gap});\n`;\n\n// a preprocessor reports what is left open itself, it's not closed here\nconst unclosed = css`\n  &:hover {\n    color: green;\n`;\n"
//   ],
//   "names": [],
//   "mappings": "AAGiB;;;;;;;;;AAUK;;;;;AAOL"
// }

import { css } from "@style-this/core";

// `cssExtension: "scss"`: preprocessor syntax is emitted as written, `//` comments aren't CSS
const comments = css`
  // todo (later
  color: red;
  // }
  &:hover {
    // don't [
    color: blue;
  }
`;

const interpolation = css`
  $gap: 4px;
  margin: #{$gap};
  width: calc(100% - #{$gap});
`;

// a preprocessor reports what is left open itself, it's not closed here
const unclosed = css`
  &:hover {
    color: green;
`;
