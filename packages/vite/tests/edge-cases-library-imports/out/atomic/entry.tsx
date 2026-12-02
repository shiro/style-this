// @ts-nocheck
import { css, joinStyles } from "@style-this/core";
// outside of the project's `node_modules`, like the workspace root's in monorepos
import { getNumber } from "some_lib";
// CommonJS, the default export is `module.exports`
import cjs, { getSize } from "cjs_lib";
import * as _styleThisClasses from "virtual:style-this:./entry.tsx.style-this.js";
import "virtual:style-this:/entry.tsx.css";
const a = _styleThisClasses.a;
// other core exports are evaluated
const b = _styleThisClasses.b;
const c = _styleThisClasses.c;
