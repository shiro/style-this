// {
//   "version": 3,
//   "file": "/packages/vite/tests/edge-cases-unclosed-css/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/edge-cases-unclosed-css/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css } from \"@style-this/core\";\n\n// these would swallow the rules after them, each one is closed at the end of its rule\nconst paren = css`width: calc(1px + 2px;`;\nconst url = css`background: url(image.png;`;\nconst bracket = css`&[href { color: red; }`;\nconst block = css`\n  &:hover {\n    color: blue;\n`;\nconst comment = css`color: green; /* unclosed`;\nconst interpolated = css`\n  ${comment.css}\n  color: yellow;\n`;\n\n// a surplus `}` closes the generated rule, the generated one isn't added on top\nconst surplus = css`color: red; }`;\n\ncss.global = css`body { margin: 0;`;\n\n// balanced, stays as it is\nconst balanced = css`content: \"(\"; /* ( */`;\n"
//   ],
//   "names": [],
//   "mappings": "AAGc;;;AACF;;;AACI;;;AACF;;;;AAIE;;;AACK;;;;AAML;;;AAEH;;AAGI"
// }

import { css } from "@style-this/core";

// these would swallow the rules after them, each one is closed at the end of its rule
const paren = css`width: calc(1px + 2px;`;
const url = css`background: url(image.png;`;
const bracket = css`&[href { color: red; }`;
const block = css`
  &:hover {
    color: blue;
`;
const comment = css`color: green; /* unclosed`;
const interpolated = css`
  ${comment.css}
  color: yellow;
`;

// a surplus `}` closes the generated rule, the generated one isn't added on top
const surplus = css`color: red; }`;

css.global = css`body { margin: 0;`;

// balanced, stays as it is
const balanced = css`content: "("; /* ( */`;
