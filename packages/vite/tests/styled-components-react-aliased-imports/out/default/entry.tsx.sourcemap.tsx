// {
//   "version": 3,
//   "file": "/packages/vite/tests/styled-components-react-aliased-imports/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/styled-components-react-aliased-imports/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { styled as s } from \"@style-this/react\";\nimport * as sr from \"@style-this/react\";\nimport * as st from \"@style-this/core\";\n\n// evaluated, keeps the core namespace import in the eval program\nconst accent = st.joinStyles(\"a\", \"b\");\n\nexport const NsAccent = sr.styled.span`\n  --accent: \"${accent}\";\n`;\n\nexport const NsLink = sr.styled.a`\n  color: blue;\n`;\n\n// shadowed by the parameter, not ours\nexport const shadowed = (s: any) => s.div`color: green;`;\n\n// not ours, must stay untouched\nconst css = (strings: TemplateStringsArray) => strings.join(\"\");\n\nexport const foreign = css`color: red;`;\n\nexport const FancyButton = s.button`\n  background: none;\n`;\n"
//   ],
//   "names": [],
//   "mappings": "AAOwB;;;AAIF;;;AAYK"
// }

import { styled as s } from "@style-this/react";
import * as sr from "@style-this/react";
import * as st from "@style-this/core";

// evaluated, keeps the core namespace import in the eval program
const accent = st.joinStyles("a", "b");

export const NsAccent = sr.styled.span`
  --accent: "${accent}";
`;

export const NsLink = sr.styled.a`
  color: blue;
`;

// shadowed by the parameter, not ours
export const shadowed = (s: any) => s.div`color: green;`;

// not ours, must stay untouched
const css = (strings: TemplateStringsArray) => strings.join("");

export const foreign = css`color: red;`;

export const FancyButton = s.button`
  background: none;
`;
