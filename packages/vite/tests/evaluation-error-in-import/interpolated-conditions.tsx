import { css } from "@style-this/core";

const isLarge = false;
const color = null;

export const button = css`
  ${isLarge && "padding: 16px;"}
  ${color}
  ${[][0]}
  ${false}${null}${undefined}
  --zero: ${0};
  background: red;
`;
