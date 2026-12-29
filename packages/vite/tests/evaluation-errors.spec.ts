import { describe, expect, test, vi } from "vitest";
import { readFile } from "fs/promises";
import { getResolver, setupPlugin } from "./util/testUtil";

type TestGlobal = typeof globalThis & { __styleThisTestGate?: (name: string) => Promise<string> };

const loadCss = async (plugin: Awaited<ReturnType<typeof setupPlugin>>, filepath: string) => {
  await plugin.transform(await readFile(filepath, "utf-8"), filepath);
  const id = plugin.resolveId(`virtual:style-this:${filepath}.${plugin.cssExtension}`, filepath);
  return plugin.load(id!);
};

describe("evaluation errors", () => {
  for (const atomic of [false, true]) {
    test(`module throwing is reported (${atomic ? "atomic" : "default"})`, async () => {
      const testDir = `${__dirname}/evaluation-error-in-import`;
      const resolver = await getResolver();
      const plugin = await setupPlugin(resolver, { atomic, debug: false });

      // the location of the evaluated code is mapped to the source
      await expect(loadCss(plugin, `${testDir}/dep.tsx`)).rejects.toMatchObject({
        message: "failed to compute color",
        loc: { file: `${testDir}/dep.tsx`, line: 4, column: 9 },
      });

      // importers evaluate the failing module again instead of reading its missing exports, the code
      // frame is of the failing module
      await expect(loadCss(plugin, `${testDir}/entry.tsx`)).rejects.toMatchObject({
        message: "failed to compute color",
        loc: { file: `${testDir}/dep.tsx`, line: 4 },
        frame: expect.stringContaining('> 4 |   throw new Error("failed to compute color");'),
      });

      // other importers of the failing module get the error too
      await expect(loadCss(plugin, `${testDir}/entry-2.tsx`)).rejects.toMatchObject({
        message: "failed to compute color",
      });

      // the compiler keeps working after the failure
      const css = await loadCss(plugin, `${testDir}/working.tsx`);
      expect(typeof css === "object" && css?.code).toContain(".button-");
    });

    test(`error in a template is located in the source (${atomic ? "atomic" : "default"})`, async () => {
      const testDir = `${__dirname}/evaluation-error-in-import`;
      const resolver = await getResolver();
      const plugin = await setupPlugin(resolver, { atomic, debug: false });

      // the column is in UTF-16 code units like JS strings, the emoji before the error is 2
      await expect(loadCss(plugin, `${testDir}/template.tsx`)).rejects.toMatchObject({
        message: "no color",
        loc: { file: `${testDir}/template.tsx`, line: 6, column: 55 },
        stack: expect.stringContaining(`at <anonymous> (${testDir}/template.tsx:6:55)`),
      });
    });

    test(`JSX that runs is reported (${atomic ? "atomic" : "default"})`, async () => {
      const filepath = `${__dirname}/evaluation-error-in-import/jsx.tsx`;
      const load = async (code: string) => {
        const plugin = await setupPlugin(await getResolver(), { atomic, debug: false });
        await plugin.transform(`import { css } from "@style-this/core";\n${code}`, filepath);
        return plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
      };

      await expect(load("const icon = { size: 4, el: <b /> };\nexport const x = css`width: ${icon.size}px;`;")).rejects.toMatchObject({
        message: expect.stringContaining("JSX can't run while evaluating styles"),
        loc: { file: filepath, line: 2 },
      });
      // it's only a function here
      const css = await load("const icon = { size: 4, el: () => <b /> };\nexport const x = css`width: ${icon.size}px;`;");
      expect(typeof css === "object" && css?.code).toContain(atomic ? ".x-" : "width: 4px;");
    });

    test(`tags used as values are reported when they're evaluated (${atomic ? "atomic" : "default"})`, async () => {
      const filepath = `${__dirname}/evaluation-error-in-import/tag-as-value.tsx`;
      const load = async (code: string) => {
        const plugin = await setupPlugin(await getResolver(), { atomic, debug: false });
        await plugin.transform(`import * as ns from "@style-this/core";\nimport { css, style, extraClass } from "@style-this/core";\n${code}`, filepath);
        return plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.css`, filepath)!);
      };

      for (const [tag, column, usage] of [
        ["css", 20, "use it as a template tag"],
        ["ns.css", 20, "use it as a template tag"],
        ["style", 20, "use it as a template tag"],
        ["extraClass('a')", 20, "call it inside a 'css' template"],
      ] as const) {
        await expect(load(`const tags = { tag: ${tag} };\nexport const x = css\`--x: \${String(tags.tag)};\`;`)).rejects.toMatchObject({
          message: expect.stringContaining(`'${tag.replace("('a')", "")}' can't be used as a value by styles, it's compiled away: ${usage}`),
          loc: { file: filepath, line: 3, column: column + 1 },
        });
      }

      // code that isn't evaluated can mention them
      const css = await load(`const pick = (tag = css) => ({ css, tag, type: ns.style });
class Tags { static get tag() { return css; } }
const theme = { size: 4, pick, Tags, isTag: (tag: unknown) => tag === css, type: typeof css, wrapped: typeof (css as unknown) };
export const x = css\`--x: \${theme.size}px \${theme.type} \${theme.wrapped}\`;`);
      expect(typeof css === "object" && css?.code).toContain("--x: 4px undefined undefined");
    });

    test(`interpolated promises and functions are reported (${atomic ? "atomic" : "default"})`, async () => {
      const testDir = `${__dirname}/evaluation-error-in-import`;
      const resolver = await getResolver();
      const plugin = await setupPlugin(resolver, { atomic, debug: false });

      await expect(loadCss(plugin, `${testDir}/interpolated-promise.tsx`)).rejects.toMatchObject({
        message: "can't interpolate a promise, interpolations aren't awaited",
        loc: { file: `${testDir}/interpolated-promise.tsx`, line: 9, column: 17 },
      });
      await expect(loadCss(plugin, `${testDir}/interpolated-function.tsx`)).rejects.toMatchObject({
        message: "can't interpolate a function, interpolate its result instead",
        loc: { file: `${testDir}/interpolated-function.tsx`, line: 4, column: 13 },
      });

      const conditional = await loadCss(plugin, `${testDir}/interpolated-conditions.tsx`);
      expect(typeof conditional === "object" && conditional?.code).not.toMatch(/false|null|undefined/);
      expect(typeof conditional === "object" && conditional?.code).toContain("--zero: 0;");

      // values with their own string conversion aren't
      const css = await loadCss(plugin, `${testDir}/custom-to-string.tsx`);
      expect(typeof css === "object" && css?.code).toContain(".button-");
    });

    test(`module dropped by a failing sibling is reported (${atomic ? "atomic" : "default"})`, async () => {
      const testDir = `${__dirname}/evaluation-error-in-import`;
      const resolver = await getResolver();
      const plugin = await setupPlugin(resolver, { atomic, debug: false });

      // both dependencies are in flight until the test settles their gates
      const gates: { name: string; reject: (error: Error) => void }[] = [];
      (globalThis as TestGlobal).__styleThisTestGate = (name) =>
        new Promise((_, reject) => gates.push({ name, reject }));
      const waitForGates = (...names: string[]) =>
        vi.waitFor(() => expect(gates.map((gate) => gate.name).sort()).toEqual(names.sort()));

      try {
        const first = loadCss(plugin, `${testDir}/entry-slow.tsx`);
        await waitForGates("size", "color");
        gates.find((gate) => gate.name === "color")!.reject(new Error("failed to compute color"));
        await expect(first).rejects.toMatchObject({ message: "failed to compute color" });

        // the dropped evaluation of `slow-dep` (its gate stays pending) didn't cache its exports, so they're
        // evaluated again
        const second = loadCss(plugin, `${testDir}/entry-slow-2.tsx`);
        await waitForGates("size", "color", "size");
        gates[2].reject(new Error("failed to compute size"));
        await expect(second).rejects.toMatchObject({ message: "failed to compute size" });
      } finally {
        delete (globalThis as TestGlobal).__styleThisTestGate;
      }
    });

    test(`invalid default export is reported (${atomic ? "atomic" : "default"})`, async () => {
      const testDir = `${__dirname}/evaluation-error-in-import`;
      const resolver = await getResolver();
      const plugin = await setupPlugin(resolver, { atomic, debug: false });

      // used to panic, which hung the evaluation. Without a location, the evaluated file is reported instead of the
      // virtual id or the importer
      await expect(loadCss(plugin, `${testDir}/entry-default-super.tsx`)).rejects.toMatchObject({
        message: "'super' keyword unexpected here",
        id: `${testDir}/default-super.tsx`,
      });
    });
  }

  // `require()` and `import()` of node modules fail in Node's module loaders, errors are located at the first frame
  // in a file instead
  test.each([false, true])("node module failing to load is located in a file (useRequire: %s)", async (useRequire) => {
    const testDir = `${__dirname}/evaluation-error-in-import`;
    const filepath = `${testDir}/node-module.tsx`;
    const loadNodeModule = async (lib: string) => {
      const resolver = { ...(await getResolver()), [lib]: `${testDir}/node_modules/${lib}/index.js` };
      const plugin = await setupPlugin(resolver, { useRequire, debug: false });
      await plugin.transform(`import { css } from "@style-this/core";\nimport { color } from "${lib}";\n\nexport const text = css\`\n  color: \${color};\n\`;\n`, filepath);
      return plugin.load(plugin.resolveId(`virtual:style-this:${filepath}.${plugin.cssExtension}`, filepath)!);
    };

    // the error message spans multiple lines (the require stack)
    await expect(loadNodeModule("cjs_missing_dep")).rejects.toMatchObject({
      message: expect.stringContaining("Cannot find module 'missing_dep'"),
      loc: { file: `${testDir}/node_modules/cjs_missing_dep/index.js`, line: 1, column: 17 },
    });

    // ES modules are located by URL
    await expect(loadNodeModule("esm_throwing")).rejects.toMatchObject({
      message: "failed to load",
      loc: { file: `${testDir}/node_modules/esm_throwing/index.mjs`, line: 1, column: 7 },
    });

    // the importer's frame is below Node's stack trace limit, the error is located in the importer
    const error = await loadNodeModule("esm_missing_dep").catch((err) => err);
    expect(error).toMatchObject({ message: expect.stringContaining("Cannot find package 'missing_dep'"), id: filepath });
    expect(error.loc).toBeUndefined();
  });
});
