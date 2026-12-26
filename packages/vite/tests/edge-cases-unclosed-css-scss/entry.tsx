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
