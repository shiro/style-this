// /packages/vite/tests/expressions-4/entry.tsx: {"__styleThis_1", "__styleThis_10", "__styleThis_11", "__styleThis_12", "__styleThis_13", "__styleThis_2", "__styleThis_3", "__styleThis_4", "__styleThis_5", "__styleThis_6", "__styleThis_7", "__styleThis_8", "__styleThis_9", "arrow", "conditional", "css", "dark", "direct", "extraClass", "hover", "mixin", "multiLevel", "patternDefault", "style"}
"use strict";
let dark = true;
let __styleThis_13 = new String("__styleThis_13-23kxiv");
__styleThis_13.css = `color: green;`;
let direct = new String("direct-jkxm38");
direct.css = `.${__styleThis_interpolation(__styleThis_13)}:hover & {
    color: red;
  }`;
let __styleThis_12 = new String("__styleThis_12-0lajop");
__styleThis_12.css = `color: white;`;
let __styleThis_11 = new String("__styleThis_11-f8lqns");
__styleThis_11.css = `color: black;`;
let conditional = new String("conditional-3k163k");
conditional.css = `.${__styleThis_interpolation(dark ? __styleThis_11 : __styleThis_12)} & {
    color: blue;
  }`;
let __styleThis_10 = new String("__styleThis_10-z0xevk");
__styleThis_10.css = `color: pink;`;
let arrow = new String("arrow-1i7cpm");
arrow.css = `.${__styleThis_interpolation((() => __styleThis_10)())} & {
    color: gray;
  }`;
let __styleThis_9 = new String("__styleThis_9-ebk52z");
__styleThis_9.css = `color: orange;`;
let __styleThis_8 = new String("__styleThis_8-k1in8h");
__styleThis_8.css = `.${__styleThis_interpolation(__styleThis_9)} & { color: purple; }`;
let multiLevel = new String("multiLevel-6no9a3");
multiLevel.css = `.${__styleThis_interpolation(__styleThis_8)} & {
    color: yellow;
  }`;
let __styleThis_7 = new String("__styleThis_7-563sxy");
__styleThis_7.css = `color: teal;`;
let hover = `.${__styleThis_interpolation(__styleThis_7)}:hover & {
    color: navy;
  }`;
let mixin = new String("mixin-3cxmv0");
mixin.css = `${__styleThis_interpolation(hover)}`;
let __styleThis_2 = new String("__styleThis_2-jwhmbc");
__styleThis_2.css = `color: coral;`;
let __styleThis_expression_4 = {};
let { patternDefault = __styleThis_2 } = __styleThis_expression_4;
let __styleThis_var_color_2 = "tan";
let __styleThis_expression_3 = [];
let [__styleThis_var_tone_1 = __styleThis_var_color_2] = __styleThis_expression_3;
let __styleThis_1 = new String("__styleThis_1-ez4tqj");
__styleThis_1.css = `.${__styleThis_interpolation(patternDefault)} & {
      color: ${__styleThis_interpolation(__styleThis_var_tone_1)};
    }`;
let __styleThis_4 = new String("__styleThis_4-4hinch");
__styleThis_4.css = `color: lime;`;
let __styleThis_3 = new String("__styleThis_3-fst6n8");
__styleThis_3.css = `.${__styleThis_interpolation(__styleThis_4)} & {
      color: maroon;
    }`;
let __styleThis_var_color_6 = "olive";
let __styleThis_var_tint_5 = `background: ${__styleThis_interpolation(__styleThis_var_color_6)};`;
let __styleThis_6 = new String("__styleThis_6-gtuzot");
__styleThis_6.css = `color: ${__styleThis_interpolation(__styleThis_var_color_6)};`;
let __styleThis_5 = new String("__styleThis_5-4dmvst");
__styleThis_5.css = `.${__styleThis_interpolation(__styleThis_6)} & {
      ${__styleThis_interpolation(__styleThis_var_tint_5)}
    }`;
return [
`.direct-jkxm38 {
${direct.css}
}`,
`.__styleThis_13-23kxiv {
${__styleThis_13.css}
}`,
`.conditional-3k163k {
${conditional.css}
}`,
`.__styleThis_12-0lajop {
${__styleThis_12.css}
}`,
`.__styleThis_11-f8lqns {
${__styleThis_11.css}
}`,
`.arrow-1i7cpm {
${arrow.css}
}`,
`.__styleThis_10-z0xevk {
${__styleThis_10.css}
}`,
`.multiLevel-6no9a3 {
${multiLevel.css}
}`,
`.__styleThis_8-k1in8h {
${__styleThis_8.css}
}`,
`.__styleThis_9-ebk52z {
${__styleThis_9.css}
}`,
`.__styleThis_7-563sxy {
${__styleThis_7.css}
}`,
`.mixin-3cxmv0 {
${mixin.css}
}`,
`.__styleThis_5-4dmvst {
${__styleThis_5.css}
}`,
`.__styleThis_6-gtuzot {
${__styleThis_6.css}
}`,
`.__styleThis_3-fst6n8 {
${__styleThis_3.css}
}`,
`.__styleThis_4-4hinch {
${__styleThis_4.css}
}`,
`.__styleThis_2-jwhmbc {
${__styleThis_2.css}
}`,
`.__styleThis_1-ez4tqj {
${__styleThis_1.css}
}`
];
