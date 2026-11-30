import { css } from "@style-this/core";
import { color } from "./theme";
import { color as rootColor, default as rootDefault } from "../theme";

export const buttonColor = color;

export const buttonStyle = css`
  color: ${color};
  background: ${rootColor};
  outline-color: ${rootDefault};
`;
