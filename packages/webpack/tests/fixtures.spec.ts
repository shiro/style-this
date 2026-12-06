import { describe, it, expect, vi, beforeAll, afterAll } from "vitest";
import { readFile } from "fs/promises";
import path from "path";
import transformLoader from "../src/loaders/transformLoader";
import atomicProgramLoader from "../src/loaders/atomicProgramLoader";
import cssLoader from "../src/loaders/cssLoader";
import { atomicLayerOrder } from "@style-this/core/plugin";
import { runLoader, virtualImport, webpackGetResolve as getResolve } from "./util";

// the vite fixtures and their snapshots, the compiler is shared, so these cover the webpack integration:
// imports resolved by webpack's resolver and the virtual modules served by the loaders
const viteTests = path.resolve(__dirname, "../../vite/tests");

// the class name hashes depend on the path relative to the cwd, pinned like the vite tests pin it
beforeAll(() => {
  vi.spyOn(process, "cwd").mockReturnValue(path.resolve(__dirname, "../../.."));
});
afterAll(() => {
  vi.restoreAllMocks();
});

/** The top level blocks of `css`, multi-line blocks (e.g. `@media`) are kept whole. */
const blocks = (css: string) => {
  const result: string[] = [];
  let depth = 0;
  for (const line of css.split("\n").filter(Boolean)) {
    if (depth === 0) result.push(line);
    else result[result.length - 1] += `\n${line}`;
    depth += (line.match(/\{/g)?.length ?? 0) - (line.match(/\}/g)?.length ?? 0);
  }
  return result;
};

/**
 * The sorted atomic rule blocks of `wrapAtomicCss` output. The CSS of a file ranks its atomic rules into `@layer rN`
 * blocks, the vite entrypoint's are a flat list, so the rank layers are unwrapped.
 */
const atomicBlocks = (css: string) => {
  const prefix = `${atomicLayerOrder}\n@layer utilities {\n`;
  if (!css.startsWith(prefix) || !css.endsWith("\n}")) return [css];
  const unwrap = (css: string): string[] =>
    blocks(css).flatMap((block) => {
      if (/^@layer r\d+(, r\d+)*;$/.test(block)) return [];
      const layer = block.match(/^@layer r\d+ \{\n([^]*)\n\}$/);
      return layer ? unwrap(layer[1]) : [block];
    });
  return unwrap(css.slice(prefix.length, -2)).sort();
};

const loadFixture = async (atomic: boolean, filepath: string) => {
  const options = { atomic };
  const ctx = { getResolve };
  const { err, result } = await runLoader(transformLoader, await readFile(filepath, "utf-8"), filepath, options, ctx);
  expect(err).toBeNull();
  const load = async (loader: typeof cssLoader, noopFile: string) => {
    const module = await runLoader(loader, "", virtualImport(filepath, result!, noopFile), options, ctx);
    expect(module.err).toBeNull();
    return module.result!;
  };
  return {
    css: await load(cssLoader, "style-this.css"),
    classes: atomic ? await load(atomicProgramLoader, "style-this.atomic-program.js") : undefined,
  };
};

describe.each([false, true])("vite fixtures (atomic: %s)", (atomic) => {
  it.each(["styled-components-react-1", "reexports-1", "reexports-2", "edge-cases-library-imports"])(
    "%s matches the vite snapshots",
    async (fixture) => {
      const dir = `${viteTests}/${fixture}`;
      const snapshot = (file: string) => readFile(`${dir}/out/${atomic ? "atomic" : "default"}/${file}`, "utf-8");
      const { css, classes } = await loadFixture(atomic, `${dir}/entry.tsx`);

      // in atomic mode, the CSS of each file includes the atomic CSS it uses (after its own CSS), rather than an
      // entrypoint with the atomic CSS of all files (a single file here)
      const atomicStart = atomic ? css.indexOf(atomicLayerOrder) : -1;
      const actual = {
        css: atomicStart === -1 ? css : css.slice(0, atomicStart).replace(/\n$/, ""),
        classes,
        atomic: atomic ? atomicBlocks(atomicStart === -1 ? "" : css.slice(atomicStart)) : undefined,
      };
      expect(actual).toEqual({
        css: await snapshot("entry.tsx.css"),
        classes: atomic ? await snapshot("entry.tsx.compile.style-this.js") : undefined,
        atomic: atomic ? atomicBlocks(await snapshot("atomic.entrypoint.css")) : undefined,
      });
    },
  );
});
