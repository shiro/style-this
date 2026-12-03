// /packages/core/dist/index.mjs (/packages/vite/tests/styled-components-react-aliased-imports/entry.tsx): {"joinStyles"}
"use strict";

global.__styleThis_value_cache_ggghhhii["/packages/core/dist/index.mjs"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/core/dist/index.mjs"] ?? {}), };

// /packages/vite/tests/styled-components-react-aliased-imports/entry.tsx: {"__styleThis__css", "accent", "st"}
"use strict";
let st = await import("file:///packages/core/dist/index.mjs");
let accent = st.joinStyles("a", "b");
let __styleThis_var_FancyButton_2 = new String("FancyButton-rkxuj4");
__styleThis_var_FancyButton_2.css = `background: none;`;
let __styleThis_var_NsLink_4 = new String("NsLink-2zwtuz");
__styleThis_var_NsLink_4.css = `color: blue;`;
let __styleThis_var_NsAccent_6 = new String("NsAccent-0xijwt");
__styleThis_var_NsAccent_6.css = `--accent: "${accent}";`;
return {
"__styleThis_var_NsAccent_6": __styleThis_var_NsAccent_6.css,
"__styleThis_var_NsLink_4": __styleThis_var_NsLink_4.css,
"__styleThis_var_FancyButton_2": __styleThis_var_FancyButton_2.css
};
