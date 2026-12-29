import { describe, expect, test } from "vitest";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mergeStyles } from "@style-this/core";
import { loadCode, setupPlugin, VIRTUAL_PREFIX } from "./util/testUtil";

const transform = async (atomic: boolean, source: string) => {
  const dir = await mkdtemp(join(tmpdir(), "style-this-merge-"));
  try {
    const file = join(dir, "entry.tsx");
    await writeFile(file, source);
    const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic, debug: false });
    const result = await plugin.transform(source, file);
    return result?.code;
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
};

describe("mergeStyles transform", () => {
  const onlyMergeStyles = `import { mergeStyles } from "@style-this/core";
import { a, b } from "./styles";

export const merged = mergeStyles(a, b);
`;

  test("non-atomic: files only importing mergeStyles get joinStyles", async () => {
    const code = await transform(false, onlyMergeStyles);
    expect(code).toContain(`import { joinStyles as mergeStyles } from "@style-this/core";`);
    expect(code).toContain("mergeStyles(a, b)");
  });

  test("atomic: files only importing mergeStyles are left untouched", async () => {
    expect(await transform(true, onlyMergeStyles)).toBeUndefined();
  });

  test("non-atomic: aliased imports keep their local name", async () => {
    const code = await transform(
      false,
      `import { css, mergeStyles as merge } from "@style-this/core";

const a = css\`
  color: red;
\`;

export const merged = merge(a, "foo");
`,
    );
    expect(code).toContain("joinStyles as merge");
    expect(code).not.toMatch(/mergeStyles as merge/);
  });

  test("namespace imports: only non-atomic members are rewritten", async () => {
    const source = `import * as st from "@style-this/core";

const a = st.css\`
  color: red;
\`;

export const merged = st.mergeStyles(a, "foo");
`;
    expect(await transform(false, source)).toContain("st.joinStyles(a, \"foo\")");
    expect(await transform(true, source)).toContain("st.mergeStyles(a, \"foo\")");
  });

  test("other imports from core are untouched", async () => {
    const code = await transform(
      false,
      `import { css, extraClass } from "@style-this/core";

export const a = css\`
  color: red;
  \${extraClass("foo")}
\`;
`,
    );
    expect(code).not.toContain("joinStyles");
  });
});

test("atomic: `border-color` only overrides the color of an earlier border side", async () => {
  const dir = await mkdtemp(join(tmpdir(), "style-this-merge-"));
  try {
    const file = join(dir, "entry.tsx");
    const source = `import { css } from "@style-this/core";

export const grayTop = css\`
  border-top: 1px solid gray;
\`;
export const redBorder = css\`
  border-color: red;
\`;
export const redTop = css\`
  border-top: 1px solid gray;
  border-color: red;
\`;
`;
    await writeFile(file, source);
    const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic: true, debug: false });
    await plugin.transform(source, file);

    const atomicModule = await loadCode(plugin, `${VIRTUAL_PREFIX}${file}.style-this.js`);
    const classes = Object.fromEntries(
      [...atomicModule.matchAll(/export const (\w+) = "(.*)"/g)].map(([, name, classList]) => [name, classList]),
    );
    // lowest precedence first
    const rules = [...(await plugin.renderAtomicCss()).matchAll(/^\.([\w-]+) \{ (.*) \}$/gm)];
    const declarations = (classList: string) =>
      rules.filter(([, className]) => classList.split(" ").includes(className)).map(([, , declaration]) => declaration);

    const redTopDeclarations = ["border-color: red", "border-top-style: solid", "border-top-width: 1px"];
    expect(declarations(classes.redTop).sort()).toEqual(redTopDeclarations);
    expect(declarations(mergeStyles(classes.grayTop, classes.redBorder)).sort()).toEqual(redTopDeclarations);

    const grayTopDeclarations = declarations(mergeStyles(classes.redBorder, classes.grayTop));
    expect(grayTopDeclarations[0]).toBe("border-color: red");
    expect(grayTopDeclarations.slice(1).sort()).toEqual([
      "border-top-color: gray",
      "border-top-style: solid",
      "border-top-width: 1px",
    ]);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
