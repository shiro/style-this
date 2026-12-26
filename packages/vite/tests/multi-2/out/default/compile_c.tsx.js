// /packages/vite/tests/multi-2/b.tsx (/packages/vite/tests/multi-2/entry.tsx): {"color", "css", "exported", "originalColor"}
"use strict";
const originalColor = __styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"]["color"];
let color = "hot" + originalColor;
let exported = new String("exported-ev01qj");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/b.tsx"] ?? {}), color};

// /packages/vite/tests/multi-2/b.tsx: {"color", "css", "exported", "originalColor"}
"use strict";
const originalColor = __styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"]["color"];
let color = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/b.tsx"]["color"];
let exported = new String("exported-ev01qj");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/b.tsx"] ?? {}), color};return [
`.exported-ev01qj {
${exported.css}
}`
];


// /packages/vite/tests/multi-2/c.tsx (/packages/vite/tests/multi-2/b.tsx): {"color", "css", "exported"}
"use strict";
let color = "pink";
let exported = new String("exported-4lyf89");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"] ?? {}), color};

// /packages/vite/tests/multi-2/c.tsx (/packages/vite/tests/multi-2/b.tsx): {"color", "css", "exported"} #2
"use strict";
let color = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"]["color"];
let exported = new String("exported-4lyf89");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"] ?? {}), color};

// /packages/vite/tests/multi-2/c.tsx: {"color", "css", "exported"}
"use strict";
let color = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"]["color"];
let exported = new String("exported-4lyf89");
exported.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/c.tsx"] ?? {}), color};return [
`.exported-4lyf89 {
${exported.css}
}`
];


// /packages/vite/tests/multi-2/entry.tsx: {"a", "color", "css"}
"use strict";
const color = __styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-2/b.tsx"]["color"];
let a = new String("a-k1mv0l");
a.css = `background: ${__styleThis_interpolation(color)};`;
return [
`.a-k1mv0l {
${a.css}
}`
];
