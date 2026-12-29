import { describe, it, expect, vi } from "vitest";
import { writeFileSync } from "fs";
import path from "path";
import transformLoader from "../src/loaders/transformLoader";
import cssLoader from "../src/loaders/cssLoader";
import { loaderState, resolveRequest, runLoader, tempDir, virtualImport } from "./util";

const styled = (color: string) => `import { css } from "@style-this/core";
export const cls = css\`
  color: ${color};
\`;
`;

const SYNTAX_ERROR = "\nconst = ;\n";

describe("transform loader errors", () => {
  it("reports syntax errors instead of hanging", async () => {
    const filepath = `${tempDir()}/syntax-error.tsx`;
    const { err } = await runLoader(transformLoader, styled("red") + SYNTAX_ERROR, filepath);

    expect(err).toBeInstanceOf(Error);
    expect(loaderState().cssFiles.has(`${filepath}.css`)).toBe(false);
  });

  it("reports the resolver's error for unresolvable imports", async () => {
    const filepath = `${tempDir()}/unresolvable.tsx`;
    const code = `import { color } from "./style-this-missing";\n${styled("${color}")}`;
    const resolveError = new Error(`Can't resolve './style-this-missing' in '${path.dirname(filepath)}'`);
    const { result } = await runLoader(transformLoader, code, filepath, {}, {
      getResolve: () => (context, request, cb) =>
        request === "./style-this-missing" ? cb(resolveError) : resolveRequest(context, request, cb),
    });
    const { err } = await runLoader(cssLoader, "", virtualImport(filepath, result!, "style-this.css"));

    expect(err?.cause).toBe(resolveError);
  });

  it("reports the location and code frame of evaluation errors, also in dependencies", async () => {
    const dir = tempDir();
    writeFileSync(`${dir}/dep.js`, `export const color = (() => {\n  throw new Error("no color");\n})();\n`);
    const filepath = `${dir}/entry.tsx`;
    const { result } = await runLoader(transformLoader, `import { color } from "./dep.js";\n${styled("${color}")}`, filepath);
    const { err } = await runLoader(cssLoader, "", virtualImport(filepath, result!, "style-this.css"));

    expect(err?.message).toBe(`${dir}/dep.js:2:9: no color

  1 | export const color = (() => {
> 2 |   throw new Error("no color");
              ^ no color
  3 | })();
  4 | 
`);
  });

  it("emits compiler warnings with their location", async () => {
    const filepath = `${tempDir()}/reassigned.tsx`;
    const emitWarning = vi.fn();
    const { err } = await runLoader(transformLoader, `let a = 1;\na = 2;\n${styled("${a}")}`, filepath, {}, { emitWarning });

    expect(err).toBeNull();
    expect(emitWarning).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        message: expect.stringMatching(`^${filepath}:2:1: 'a' is assigned more than once`),
      }),
    );
  });

  it("emits the warnings of dependencies once", async () => {
    const dir = tempDir();
    // the import delays the evaluation, both files start one before its values are cached
    writeFileSync(`${dir}/tokens.js`, `export const red = "red";\n`);
    writeFileSync(
      `${dir}/dep.js`,
      `import { red } from "./tokens.js";\nlet color = red;\ncolor = "blue";\nexport { color };\n`,
    );
    const code = `import { color } from "./dep.js";\n${styled("${color}")}`;
    const emitWarning = vi.fn();
    const load = async (filepath: string) => {
      const { result } = await runLoader(transformLoader, code, filepath, {}, { emitWarning });
      const { err } = await runLoader(cssLoader, "", virtualImport(filepath, result!, "style-this.css"));
      expect(err).toBeNull();
    };

    await Promise.all([load(`${dir}/a.tsx`), load(`${dir}/b.tsx`)]);
    expect(emitWarning).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        message: expect.stringMatching(`^${dir}/dep.js:3:1: 'color' is assigned more than once`),
      }),
    );
  });

  it("evaluates the CSS once a syntax error is fixed", async () => {
    const filepath = `${tempDir()}/recover.tsx`;
    const transform = (code: string) => runLoader(transformLoader, code, filepath);
    const css = async (code: string) => {
      const { err, result } = await transform(code);
      expect(err).toBeNull();
      return runLoader(cssLoader, "", virtualImport(filepath, result!, "style-this.css"));
    };

    expect((await transform(styled("red") + SYNTAX_ERROR)).err).toBeInstanceOf(Error);
    expect(await css(styled("red"))).toEqual({ err: null, result: expect.stringContaining("color: red") });

    // a failure after a cached evaluation must not keep the outdated CSS
    expect((await transform(styled("blue") + SYNTAX_ERROR)).err).toBeInstanceOf(Error);
    expect(await css(styled("blue"))).toEqual({ err: null, result: expect.stringContaining("color: blue") });
  });
});
