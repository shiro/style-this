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
