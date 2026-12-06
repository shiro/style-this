import { describe, it, expect } from "vitest";
import { writeFileSync } from "fs";
import transformLoader from "../src/loaders/transformLoader";
import cssLoader from "../src/loaders/cssLoader";
import { failIfHangs, runLoader, tempDir, virtualImport, webpackGetResolve as getResolve } from "./util";

const cssImport = `import { css } from "@style-this/core";`;

/** Writes `files` to a temporary directory, the loaders run on them like webpack would. */
const setup = (files: Record<string, string>) => {
  const dir = tempDir();
  for (const [name, code] of Object.entries(files)) writeFileSync(`${dir}/${name}`, code);
  const dependencies = new Set<string>();
  const ctx = { getResolve, addDependency: (file: string) => dependencies.add(file) };

  const transform = async (name: string) => {
    const filepath = `${dir}/${name}`;
    const { err, result } = await failIfHangs(
      runLoader(transformLoader, files[name], filepath, {}, ctx),
      `transform of ${name}`,
    );
    expect(err).toBeNull();
    return { filepath, result: result! };
  };
  const css = async ({ filepath, result }: Awaited<ReturnType<typeof transform>>) => {
    const resource = virtualImport(filepath, result, "style-this.css");
    const { err, result: code } = await failIfHangs(runLoader(cssLoader, "", resource, {}, ctx), `CSS of ${filepath}`);
    if (err) throw err;
    return code;
  };
  return { dir, dependencies, transform, css, cssOf: async (name: string) => css(await transform(name)) };
};

describe("JSON imports", () => {
  it("evaluates the imports of JSON files and their edits", async () => {
    const { dir, dependencies, cssOf } = setup({
      "theme.json": `{ "color": "red", "size": 4, "nested": { "font": "serif" } }\n`,
      "imports.tsx": `${cssImport}
import theme from "./theme.json";
import { size } from "./theme.json";
import * as all from "./theme.json";

export const style = css\`
  color: \${theme.color};
  gap: \${size}px;
  font-family: \${all.nested.font};
\`;
`,
    });

    expect(await cssOf("imports.tsx")).toMatch(/color: red;\s+gap: 4px;\s+font-family: serif;/);
    // webpack rebuilds the importer when the JSON file changes
    expect(dependencies).toContain(`${dir}/theme.json`);

    writeFileSync(`${dir}/theme.json`, `{ "color": "blue", "size": 8, "nested": { "font": "serif" } }\n`);
    expect(await cssOf("imports.tsx")).toMatch(/color: blue;\s+gap: 8px;/);
  });
});

describe("circular imports", () => {
  // webpack runs the loaders of the modules of a cycle concurrently
  it("reports components styling each other instead of hanging", async () => {
    const { dir, transform, css } = setup({
      "a.tsx": `${cssImport}
import { bStyle } from "./b";

export const aStyle = css\`
  & .\${bStyle} { color: blue; }
\`;
`,
      "b.tsx": `${cssImport}
import { aStyle } from "./a";

export const bStyle = css\`
  & .\${aStyle} { color: pink; }
\`;
`,
    });
    const circularError = (from: string, to: string) =>
      `circular import of '${dir}/${to}' from '${dir}/${from}', its values can't be used before it's evaluated`;

    const [a, b] = await Promise.all([transform("a.tsx"), transform("b.tsx")]);
    expect(await Promise.allSettled([css(a), css(b)])).toMatchObject([
      { status: "rejected", reason: { message: expect.stringContaining(circularError("b.tsx", "a.tsx")) } },
      { status: "rejected", reason: { message: expect.stringContaining(circularError("a.tsx", "b.tsx")) } },
    ]);
  });
});
