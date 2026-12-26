import { css } from "@style-this/core";

const size = Object.assign(() => 4, { toString: () => "4px" });
const color = Object.assign(Promise.resolve("red"), { [Symbol.toPrimitive]: () => "red" });

export const button = css`
  margin: ${size};
  color: ${color};
`;
