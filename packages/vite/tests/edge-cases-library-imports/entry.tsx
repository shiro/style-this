import { css, joinStyles } from "@style-this/core";
// outside of the project's `node_modules`, like the workspace root's in monorepos
import { getNumber } from "some_lib";

const a = css`
  margin: ${getNumber()};
`;

// other core exports are evaluated
const b = css`
  content: "${joinStyles("x", "y")}";
`;
