// {
//   "version": 3,
//   "file": "/packages/vite/tests/atomic-global-1/entry.tsx.css",
//   "sources": [
//     "/packages/vite/tests/atomic-global-1/entry.tsx"
//   ],
//   "sourcesContent": [
//     "import { css } from \"@style-this/core\";\nimport * as st from \"@style-this/core\";\nimport \"@style-this/core/atomic\";\n\nconst accent = \"coral\";\n\nexport const mainStyle = css`\n  background: red;\n  padding: 20px;\n`;\n\n// emitted as-is, without a wrapping class, the statement is removed\ncss.global = css`\n  .Global__Main {\n    background: ${accent};\n    margin: 10px;\n  }\n\n  @media (max-width: 600px) {\n    .Global__Main {\n      background: blue;\n    }\n  }\n`;\n\nst.css.global = st.css`\n  body {\n    margin: 0;\n  }\n`;\n"
//   ],
//   "names": [],
//   "mappings": "AAMyB;;;;AAMZ;;;;;;;;;;;AAaG"
// }

import { css } from "@style-this/core";
import * as st from "@style-this/core";
import "@style-this/core/atomic";

const accent = "coral";

export const mainStyle = css`
  background: red;
  padding: 20px;
`;

// emitted as-is, without a wrapping class, the statement is removed
css.global = css`
  .Global__Main {
    background: ${accent};
    margin: 10px;
  }

  @media (max-width: 600px) {
    .Global__Main {
      background: blue;
    }
  }
`;

st.css.global = st.css`
  body {
    margin: 0;
  }
`;
