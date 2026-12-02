// @ts-nocheck
import { css, joinStyles } from "@style-this/core";
// outside of the project's `node_modules`, like the workspace root's in monorepos
import { getNumber } from "some_lib";
// CommonJS, the default export is `module.exports`
import cjs, { getSize } from "cjs_lib";
import "virtual:style-this:/entry.tsx.css";
const a = "a-6rw5yr";
// other core exports are evaluated
const b = "b-4t638l";
const c = "c-tej8d6";
