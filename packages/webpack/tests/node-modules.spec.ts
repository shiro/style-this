import { mkdirSync, writeFileSync } from "fs";
import { it, expect } from "vitest";
import transformLoader from "../src/loaders/transformLoader";
import cssLoader from "../src/loaders/cssLoader";
import { runLoader, tempDir, virtualImport } from "./util";

// the library is outside the project's `node_modules`, like the workspace root's in monorepos, `useRequire` is
// Turbopack's
it.each([false, true])("loads dependencies resolved from the importer (useRequire: %s)", async (useRequire) => {
  const filepath = `${__dirname}/library-imports/entry.tsx`;
  const code = 'import { css } from "@style-this/core";\nimport { color } from "some_lib";\nexport const cls = css`color: ${color};`;\n';

  const { result } = await runLoader(transformLoader, code, filepath, { useRequire });
  const css = await runLoader(cssLoader, "", virtualImport(filepath, result!, "style-this.css"), { useRequire });

  expect(css).toEqual({ err: null, result: expect.stringContaining("color: red") });
});

it.each([false, true])("default imports of CommonJS and ES packages (useRequire: %s)", async (useRequire) => {
  const dir = tempDir();
  const addPackage = (name: string, code: string, type = "commonjs") => {
    mkdirSync(`${dir}/node_modules/${name}`, { recursive: true });
    writeFileSync(`${dir}/node_modules/${name}/package.json`, JSON.stringify({ name, type, main: "index.js" }));
    writeFileSync(`${dir}/node_modules/${name}/index.js`, code);
  };
  addPackage("cjs", 'exports.color = "red";\nexports.gap = "1px";');
  addPackage("esm", 'export default { color: "green" };\nexport const gap = "2px";', "module");
  addPackage("transpiled", 'exports.__esModule = true;\nexports.default = { color: "blue" };\nexports.gap = "3px";');

  const filepath = `${dir}/entry.tsx`;
  // `import()` is Node's, its default export of transpiled modules is still `module.exports`
  const code = `import { css } from "@style-this/core";
import cjs, { gap as cjsGap } from "cjs";
import esm, { gap as esmGap } from "esm";
import transpiled, { gap as transpiledGap } from "transpiled";
export const cls = css\`
  --cjs: \${cjs.color} \${cjsGap};
  --esm: \${esm.color} \${esmGap};
  --transpiled: \${${useRequire ? "transpiled" : "transpiled.default"}.color} \${transpiledGap};
\`;
`;
  const { result } = await runLoader(transformLoader, code, filepath, { useRequire });
  const css = await runLoader(cssLoader, "", virtualImport(filepath, result!, "style-this.css"), { useRequire });

  expect(css.err).toBeNull();
  expect(css.result).toMatch(/--cjs: red 1px;\s+--esm: green 2px;\s+--transpiled: blue 3px;/);
});
