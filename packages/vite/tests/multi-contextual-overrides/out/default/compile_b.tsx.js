// /packages/vite/tests/multi-contextual-overrides/b.tsx (/packages/vite/tests/multi-contextual-overrides/entry.tsx): {"color", "css", "inner"}
"use strict";
let color = "blue";
let inner = new String("inner-wxav4x");
inner.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"] ?? {}), color,inner};

// /packages/vite/tests/multi-contextual-overrides/b.tsx: {"color", "css", "inner"}
"use strict";
let color = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"]["color"];
let inner = global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"]["inner"];
inner.css = `background: ${__styleThis_interpolation(color)};`;

global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"] = {...(global.__styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"] ?? {}), color};return [
`.inner-wxav4x {
${inner.css}
}`
];


// /packages/vite/tests/multi-contextual-overrides/entry.tsx: {"css", "inner", "outer"}
"use strict";
const inner = __styleThis_value_cache_ggghhhii["/packages/vite/tests/multi-contextual-overrides/b.tsx"]["inner"];
let outer = new String("outer-folqvg");
outer.css = `.${__styleThis_interpolation(inner)} {
    background: "red";
  }`;
return [
`.outer-folqvg {
${outer.css}
}`
];
