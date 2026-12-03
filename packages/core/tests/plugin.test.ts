import { readFileSync } from "fs";
import path from "path";
import { describe, it, expect } from "vitest";
import { atomicLayerOrder, isInNodeModules } from "../src/plugin";

describe("isInNodeModules", () => {
  it.each([
    ["C:\\app\\node_modules\\lib\\index.js", true],
    // e.g. the workspace root's in monorepos
    ["/repo/node_modules/.pnpm/lib@1.0.0/node_modules/lib/index.js", true],
    ["C:\\app\\src\\node_modules.ts", false],
  ])("%s", (filepath, expected) => {
    expect(isInNodeModules(filepath)).toBe(expected);
  });
});

// the atomic entrypoint of the webpack and Next plugins is a static file
it.each(["webpack", "next"])("the atomic layer order of @style-this/%s matches", (plugin) => {
  const css = readFileSync(path.join(__dirname, "../..", plugin, "style-this.atomic-layers.css"), "utf-8");
  expect(css.split("\n").filter((line) => line.startsWith("@layer"))).toEqual([atomicLayerOrder]);
});
