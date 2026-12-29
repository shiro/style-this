import { describe, expect, test } from "vitest";
import { mkdtemp, realpath, rm, writeFile } from "fs/promises";
import { tmpdir } from "os";
import { join } from "path";
import { pathToFileURL } from "url";
import { build, type Rollup } from "vite";
import vitePlugin from "../src/index";
import {
  ATOMIC_ENTRYPOINT_ID,
  createEnvironment,
  evaluateProgramBothModes,
  failIfHangs,
  getResolver,
  loadCode,
  setupPlugin,
} from "./util/testUtil";

describe("correctness", () => {
  test("correctness-1", async (ctx) => {
    const testDir = `${__dirname}/${ctx.task.name}`;
    const resolver = await getResolver();

    await evaluateProgramBothModes(testDir, "entry.tsx", resolver);
  });

  test("`import.meta` works in evaluated code", async () => {
    const plugin = await setupPlugin(await getResolver());
    const filepath = `${__dirname}/import-meta.tsx`;
    await plugin.transform(
      `import { css } from "@style-this/core";
const color = import.meta.env.DEV ? "red" : "blue";
export const a = css\`color: \${color}; content: "\${import.meta.url} \${import.meta.filename}"\`;`,
      filepath,
    );
    const css = await loadCode(plugin, plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
    expect(css).toContain("color: red");
    expect(css).toContain(`"${pathToFileURL(filepath)} ${filepath}"`);
  });

  test("`import.meta` of a dependency is its own", async () => {
    const dir = await mkdtemp(join(tmpdir(), "style-this-import-meta-"));
    try {
      const dependency = join(dir, "dep.ts");
      await writeFile(dependency, "export const file = import.meta.filename;\n");
      const filepath = join(dir, "entry.tsx");
      const plugin = await setupPlugin(await getResolver());
      await plugin.transform(
        `import { css } from "@style-this/core";\nimport { file } from "./dep";\nexport const a = css\`content: "\${file}";\`;`,
        filepath,
      );
      const css = await loadCode(plugin, plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
      expect(css).toContain(`"${dependency}"`);
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });

  test("reading `import.meta.env` in uncalled code builds", async () => {
    const plugin = await setupPlugin(await getResolver());
    const filepath = `${__dirname}/import-meta-uncalled.tsx`;
    await plugin.transform(
      `import { css } from "@style-this/core";
export const mode = () => import.meta.env.MODE;
export const a = css\`color: red;\`;`,
      filepath,
    );
    const css = await loadCode(plugin, plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
    expect(css).toContain("color: red");
  });

  test("a reused plugin instance evaluates styles again when `env` changes", async () => {
    const root = await realpath(await mkdtemp(join(tmpdir(), "style-this-env-change-")));
    const write = (file: string, code: string) => writeFile(join(root, file), code);
    const plugin = vitePlugin();
    const buildCss = async (mode: string) => {
      const { output } = (await build({
        root,
        mode,
        configFile: false,
        logLevel: "silent",
        plugins: [plugin],
        build: {
          write: false,
          minify: false,
          rollupOptions: { input: join(root, "entry.ts"), external: ["@style-this/core"], preserveEntrySignatures: "strict" },
        },
      })) as Rollup.RollupOutput;
      return output.map((file) => (file.type === "asset" ? file.source : "")).join("");
    };
    try {
      await write("theme.ts", "export const mode = import.meta.env.MODE;\n");
      await write(
        "imported.ts",
        `import { css } from "@style-this/core";\nimport { mode } from "./theme";\nexport const a = css\`--imported: \${mode};\`;`,
      );
      await write(
        "entry.ts",
        `import { css } from "@style-this/core";\nexport * from "./imported";\nexport const b = css\`--direct: \${import.meta.env.MODE};\`;`,
      );

      for (const mode of ["first", "second"]) {
        const css = await buildCss(mode);
        expect(css).toContain(`--direct: ${mode}`);
        expect(css).toContain(`--imported: ${mode}`);
      }
    } finally {
      await rm(root, { recursive: true, force: true });
    }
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

  test.each([
    ["default", false, "export const x = css`color: red; } margin: 0;`", "the styles after it aren't part of the class and the next rule can break"],
    ["atomic", true, "export const x = css`color: red; } margin: 0;`", "it was ignored"],
    ["default", false, "    css.global = css`body { margin: 0; } }`", "it can break the rule after it"],
    ["atomic", true, "    css.global = css`body { margin: 0; } }`", "it can break the rule after it"],
  ])("warns about a stray closing brace, %s mode", async (_, atomic, statement, effect) => {
    const filepath = `${__dirname}/stray-brace.tsx`;
    const code = `import { css } from "@style-this/core";\n${statement};`;
    const plugin = await setupPlugin(await getResolver(), { atomic });
    await plugin.transform(code, filepath);
    // the CSS is only known once it's evaluated
    await plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);

    expect(plugin.warn).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        message: `this CSS has a '}' without a '{', ${effect}`,
        loc: { file: filepath, line: 2, column: 18 },
      }),
    );
  });

  test.each([false, true])("top-level at-rules are moved out of the class (atomic: %s)", async (atomic) => {
    const filepath = `${__dirname}/keyframes.tsx`;
    const plugin = await setupPlugin(await getResolver(), { atomic });
    await plugin.transform(
      `import { css } from "@style-this/core";
export const x = css\`
  animation: spin 1s;
  @keyframes spin { to { rotate: 360deg; } }
  &:hover { color: red; }
\`;`,
      filepath,
    );
    const css = await plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
    const code = typeof css === "object" ? css?.code : undefined;
    expect(code).toMatch(/&:hover { color: red; }\s*}\s*@keyframes spin { to { rotate: 360deg; } }/);
  });

  // atomic mode splits the CSS of a block into declarations and validates them as CSS
  test.each<[string, { atomic: boolean; cssExtension?: string }, boolean]>([
    ["atomic, scss", { atomic: true, cssExtension: "scss" }, true],
    ["atomic, less", { atomic: true, cssExtension: "less" }, true],
    ["atomic, css", { atomic: true }, false],
    ["atomic, module.css", { atomic: true, cssExtension: "module.css" }, false],
    ["default, scss", { atomic: false, cssExtension: "scss" }, false],
  ])("warns about atomic mode with a preprocessor extension: %s", async (_, options, warns) => {
    const plugin = await setupPlugin(await getResolver(), options);

    expect(plugin.logWarn.mock.calls.map(([warning]) => warning)).toEqual(
      warns
        ? [`[style-this] atomic mode doesn't support the '${options.cssExtension}' cssExtension, styles aren't atomized and are emitted as in default mode`]
        : [],
    );
  });

  test.each([
    ["build", false],
    ["dev server", true],
  ])("atomic mode with a preprocessor extension emits styles like default mode, %s", async (_, dev) => {
    const plugin = await setupPlugin(await getResolver(), { atomic: true, cssExtension: "scss", debug: false });
    // atomic mode waits for the atomic modules of transformed files, with the compiler's atomic mode off none is evaluated
    if (dev) plugin.configureServer({ environments: { client: createEnvironment("client", "client") } });
    const filepath = `${__dirname}/atomic-scss.tsx`;
    const code = "import { css } from \"@style-this/core\";\nexport const x = css`\n  // (\n  $gap: 4px;\n  margin: #{$gap};\n`;";
    const transformed = await plugin.transform(code, filepath);

    const stylesheet = await failIfHangs(plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.scss`, filepath)!), "stylesheet");
    expect(stylesheet?.code).toContain("// (\n  $gap: 4px;\n  margin: #{$gap};");
    // nothing is atomized, the compiler doesn't evaluate an atomic program
    expect(transformed?.code).not.toContain(".style-this.js");
    // the atomic entrypoint is a no-op, and the query variants don't warn in builds
    expect(await failIfHangs(loadCode(plugin, ATOMIC_ENTRYPOINT_ID), "atomic entrypoint")).toContain("no-op in non-atomic mode");
    plugin.resolveId("@style-this/core/atomic?inline", filepath);
    expect(plugin.warn).not.toHaveBeenCalled();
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

  test.each([
    ["React styled", 'import { styled } from "@style-this/react";\nexport const a = (styled)("div")`color: red;`;\nexport const b = (styled)(a)`color: red;`;\nexport const c = (styled).div`color: red;`;\nexport const d = (styled as any)("div")`color: red;`;'],
    ["Solid styled", 'import { styled } from "@style-this/solid";\nexport const a = (styled)("div")`color: red;`;\nexport const b = (styled)(a)`color: red;`;\nexport const c = (styled).div`color: red;`;\nexport const d = (styled as any)("div")`color: red;`;'],
    ["namespace members", 'import * as ns from "@style-this/core";\nexport const a = (ns as any).css`color: red;`;\nexport const b = (ns).css`color: red;`;\nexport const c = (ns! satisfies any).css`color: red;`;'],
    ["extraClass", 'import { css, extraClass } from "@style-this/core";\nexport const a = css`\n  ${(extraClass)("foo")}\n  ${(extraClass as any)("bar")}\n  color: red;\n`;'],
  ])("compiles wrapped tags: %s", async (name, code) => {
    for (const atomic of [false, true]) {
      const filepath = `${__dirname}/wrapped-tags.tsx`;
      const plugin = await setupPlugin({ ...(await getResolver()), "@style-this/react": "" }, { atomic, debug: false });
      const transformed = await plugin.transform(code, filepath);
      expect(transformed?.code).not.toContain("color: red");

      const css = await plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
      const styles = atomic ? await plugin.renderAtomicCss() : typeof css === "object" ? css?.code : undefined;
      expect(styles).toContain("color: red");

      const classes = atomic ? await loadCode(plugin, plugin.resolveId(`virtual:style-this:${filepath}.style-this.js`, filepath)!) : transformed?.code;
      // eslint-disable-next-line vitest/no-conditional-expect -- only the `extraClass` case adds classes
      if (name === "extraClass") expect(classes).toMatch(/bar foo/);
    }
  });
});
