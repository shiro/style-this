import { describe, expect, test } from "vitest";
import { getResolver, loadCode, setupPlugin, VIRTUAL_PREFIX } from "./util/testUtil";

const filepath = `${__dirname}/atomic-order.tsx`;

const template = (css: string) => `import { css } from "@style-this/core";
export const a = css\`${css}\`;
`;

const styled = (css: string) => `import { styled } from "@style-this/react";
export const A = styled.div<{ c: string }>\`${css}\`;
`;

const build = async (source: string, atomic: boolean) => {
  const plugin = await setupPlugin(await getResolver(), { atomic, debug: false });
  await plugin.transform(source, filepath);
  return loadCode(plugin, `${VIRTUAL_PREFIX}${filepath}.css`);
};

const rejected = [
  [template("border-top: var(--b); border-color: red"), "border-color", "border-top", "border-top-color"],
  [
    styled("border-top: 1px solid ${(p) => p.c}; border-color: red"),
    "border-color",
    "border-top",
    "border-top-color",
  ],
  [template("border-inline: var(--x); border-color: red"), "border-color", "border-inline", "border-inline-color"],
  [
    template("border-inline-start: var(--b); border-inline: 1px solid red; border-color: orange"),
    "border-color",
    "border-inline-start",
    "border-inline-start-color",
  ],
  [template("text-wrap: balance; white-space: nowrap"), "white-space", "text-wrap", "text-wrap-style"],
];

const accepted = [
  template("border-color: red; border-top: var(--b)"),
  template("border-top: var(--b); border-top-color: red"),
  template("border-top: 1px solid var(--c); border-color: red"),
  template("border-top: var(--b); border: 0"),
  template("border-inline-width: 6px; border-inline: 1px solid red; border-inline-start: var(--b)"),
  // the rewrites of the errors
  template("border-color: red; border-top: var(--b); border-top-color: red"),
  template("white-space: nowrap; text-wrap-style: balance"),
  template("margin-top: 0; margin-inline: auto"),
  template("padding-left: 0; padding-inline: 8px"),
];

describe("declarations atomic mode can't order", () => {
  test.each(rejected)("fail the build: %s", async (source, property, earlier, narrower) => {
    await expect(build(source!, true)).rejects.toMatchObject({
      message: `'${property}' can't override the '${earlier}' before it in atomic mode, declare it first and set only what's needed after it, e.g. with '${narrower}'`,
      loc: { file: filepath, line: 2 },
    });
  });

  test.each(accepted)("others build: %s", async (source) => {
    await expect(build(source, true)).resolves.toBeTypeOf("string");
  });

  test.each([...rejected.map(([source]) => source!), ...accepted])("default mode builds %s", async (source) => {
    await expect(build(source, false)).resolves.toContain(".");
  });
});
