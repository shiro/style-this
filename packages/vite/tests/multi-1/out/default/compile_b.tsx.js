// /packages/vite/tests/multi-1/b.tsx (/packages/vite/tests/multi-1/entry.tsx): {"color", "css", "exported"}
"use strict";
let color = "red";
let exported = new String("exported-w5y7wh");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-1/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-1/b.tsx"] ?? {}), color};

// /packages/vite/tests/multi-1/b.tsx: {"color", "css", "exported"}
"use strict";
let color = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-1/b.tsx"]["color"];
let exported = new String("exported-w5y7wh");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-1/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-1/b.tsx"] ?? {}), color};return [
`.exported-w5y7wh {
${exported.css}
}`
];


// /packages/vite/tests/multi-1/entry.tsx: {"a", "color", "css"}
"use strict";
const color = __styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-1/b.tsx"]["color"];
let a = new String("a-8pm3ch");
a.css = `background: ${__styleThis_interpolation(color)};`;
return [
`.a-8pm3ch {
${a.css}
}`
];
