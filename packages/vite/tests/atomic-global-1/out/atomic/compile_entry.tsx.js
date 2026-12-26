// /packages/vite/tests/atomic-global-1/entry.tsx: {"__styleThis_global_1", "__styleThis_global_2", "accent", "css", "mainStyle"}
"use strict";
let accent = "coral";
let mainStyle = new String("mainStyle-yrk9uz");
mainStyle.css = `background: red;
  padding: 20px;`;
let __styleThis_global_2 = new String("__styleThis_global_2");
__styleThis_global_2.css = `.Global__Main {
    background: ${__styleThis_interpolation(accent)};
    margin: 10px;
  }

  @media (max-width: 600px) {
    .Global__Main {
      background: blue;
    }
  }`;
let __styleThis_global_1 = new String("__styleThis_global_1");
__styleThis_global_1.css = `body {
    margin: 0;
  }`;
return {
"mainStyle": mainStyle.css,
"__styleThis_global_2": __styleThis_global_2.css,
"__styleThis_global_1": __styleThis_global_1.css
};
