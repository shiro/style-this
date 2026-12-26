import { describe, expect, test } from "vitest";
import { mkdtemp, rm, writeFile } from "fs/promises";
import { tmpdir } from "os";
import { join } from "path";
import { evaluateProgramBothModes, getResolver, setupPlugin } from "./util/testUtil";

describe("correctness", () => {
  test("correctness-1", async (ctx) => {
    const testDir = `${__dirname}/${ctx.task.name}`;
    const resolver = await getResolver();

    await evaluateProgramBothModes(testDir, "entry.tsx", resolver);
  });

  // they used to be undeclared in the evaluated program
  test.each([
    ["for-of", "for (const x of [1]) css`margin: ${x}px;`;"],
    ["for", "for (let x = 0; x < 1; x++) css`margin: ${x}px;`;"],
    ["var loop", "function f() { for (var x of [1]); return css`margin: ${x}px;`; }"],
    ["catch", "try {} catch (x) { css`margin: ${x}px;`; }"],
    ["rest parameter", "const f = (...[x]) => css`margin: ${x}px;`;"],
  ])("%s bindings are dynamic", async (_, code) => {
    const plugin = await setupPlugin(await getResolver());
    await expect(
      plugin.transform(`import { css } from "@style-this/core";\n${code}`, `${__dirname}/bindings.tsx`),
    ).rejects.toMatchObject({ message: expect.stringContaining("tried to access dynamic variable 'x'") });
  });

  // the evaluated program declares variables with their initializer, e.g. the `var` below the use used to win
  test.each([
    ["redeclared vars", "var a = 1;\nexport const x = css`margin: ${a}px;`;\nvar a = 2;", { line: 4, column: 5 }],
    ["reassigned variables", "let a = 1;\na = 2;\nexport const x = css`margin: ${a}px;`;", { line: 3, column: 1 }],
    ["destructuring assignments", "let a = 1;\n({ a } = { a: 2 });\nexport const x = css`margin: ${a}px;`;", { line: 3, column: 4 }],
    ["function scopes", "function f() {\n  let a = 1;\n  a++;\n  return css`margin: ${a}px;`;\n}\nexport const x = f();", { line: 4, column: 3 }],
    ["unused variables", "var a = 1;\nvar a = 2;\nexport const x = css`margin: 0;`;", undefined],
    ["nested functions", "let a = 1;\nexport const reset = () => { a = 2; };\nexport const x = css`margin: ${a}px;`;", undefined],
  ])("warns about variables assigned more than once: %s", async (_, code, loc) => {
    const plugin = await setupPlugin(await getResolver());
    const filepath = `${__dirname}/reassigned.tsx`;
    await plugin.transform(`import { css } from "@style-this/core";\n${code}`, filepath);

    // eslint-disable-next-line vitest/no-conditional-expect -- `loc` comes from the test table, every case asserts exactly once
    if (!loc) return expect(plugin.warn).not.toHaveBeenCalled();
    expect(plugin.warn).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        message: "'a' is assigned more than once, styles may be evaluated with a different value than at runtime",
        id: filepath,
        loc: { file: filepath, ...loc },
      }),
    );
  });

  test("warns about variables of dependencies assigned more than once", async () => {
    const dir = await mkdtemp(join(tmpdir(), "style-this-reassigned-"));
    try {
      await writeFile(join(dir, "dep.ts"), "var a = 1;\nexport const b = a;\nvar a = 2;\n");
      const filepath = join(dir, "entry.tsx");
      const plugin = await setupPlugin(await getResolver());
      await plugin.transform(
        `import { css } from "@style-this/core";\nimport { b } from "./dep";\nexport const x = css\`margin: \${b}px;\`;`,
        filepath,
      );
      // dependencies are evaluated with the CSS
      await plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);

      expect(plugin.warn).toHaveBeenCalledExactlyOnceWith(
        expect.objectContaining({ id: join(dir, "dep.ts"), loc: { file: join(dir, "dep.ts"), line: 3, column: 5 } }),
      );
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });

  // declarations used to be walked twice, doubling the time with each nesting level
  test("deeply nested function and class declarations", async () => {
    let body = "return css`color: red;`;";
    // both in every level, so walking either twice still doubles the time per level
    for (let i = 0; i < 22; i++) {
      body = `function f${i}() { class C${i} { static f() { ${body} } }\nreturn C${i}.f(); }\nreturn f${i}();`;
    }
    const code = `import { css } from "@style-this/core";\nfunction f() { ${body} }\nexport const nested = css\`\${f().css}\`;`;
    const filepath = `${__dirname}/nested.tsx`;
    const plugin = await setupPlugin(await getResolver());

    const start = performance.now();
    await plugin.transform(code, filepath);
    expect(performance.now() - start).toBeLessThan(1000);

    const css = await plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
    expect(css?.code).toMatch(/\.nested-\w+ \{\s*color: red;\s*\}/);
  });
});
