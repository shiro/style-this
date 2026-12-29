import { mkdir, mkdtemp, realpath, rm, writeFile } from "fs/promises";
import { tmpdir } from "os";
import { dirname, join } from "path";
import { expect, test } from "vitest";
import { build, type Rollup } from "vite";
import vitePlugin from "../src/index";

test.each([{ atomic: false }, { atomic: true }])(
  "relative urls are resolved from the style's file (atomic: $atomic)",
  async ({ atomic }) => {
    const root = await realpath(await mkdtemp(join(tmpdir(), "style-this-css-urls-")));
    try {
      for (const file of ["image.png", "font.woff2", "global.png"])
        await writeFile(join(root, file), Buffer.alloc(5000, file));
      await writeFile(
        join(root, "entry.ts"),
        `import "@style-this/core/atomic";
import { css } from "@style-this/core";
css.global = css\`body { background: url("./global.png") }\`;
export const style = css\`
  background: url(./image.png?a);
  @font-face {
    font-family: a;
    src: url(./font.woff2);
  }
\`;
`,
      );
      const { output } = (await build({
        root,
        configFile: false,
        logLevel: "silent",
        plugins: [vitePlugin({ atomic })],
        build: {
          write: false,
          rollupOptions: { input: join(root, "entry.ts"), external: ["@style-this/core"], preserveEntrySignatures: "strict" },
        },
      })) as Rollup.RollupOutput;

      const css = output.find((file) => file.fileName.endsWith(".css")) as Rollup.OutputAsset;
      expect(css.source).toMatch(/url\("?\/assets\/image-[\w-]+\.png\?a"?\)/);
      expect(css.source).toMatch(/@font-face\s*{[^}]*url\("?\/assets\/font-[\w-]+\.woff2"?\)/);
      expect(css.source).toMatch(/body\s*{[^}]*url\("?\/assets\/global-[\w-]+\.png"?\)/);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
);

const style = `import { css } from "@style-this/core";
export const style = css\`background: url(./images/a.png)\`;
`;

const withProject = async (files: Record<string, string | Buffer>, run: (dir: string) => Promise<void>) => {
  const dir = await realpath(await mkdtemp(join(tmpdir(), "style-this-css-urls-")));
  try {
    for (const [file, content] of Object.entries(files)) {
      await mkdir(dirname(join(dir, file)), { recursive: true });
      await writeFile(join(dir, file), content);
    }
    await run(dir);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
};

/** The CSS of a build of `entry` with its assets inlined, so their content shows which file was used. */
const buildCss = async (root: string, entry: string, plugin = vitePlugin()) => {
  const { output } = (await build({
    root,
    configFile: false,
    logLevel: "silent",
    plugins: [plugin],
    build: {
      write: false,
      assetsInlineLimit: 100_000,
      rollupOptions: { input: entry, external: ["@style-this/core"], preserveEntrySignatures: "strict" },
    },
  })) as Rollup.RollupOutput;
  return (output.find((file) => file.fileName.endsWith(".css")) as Rollup.OutputAsset).source;
};

const inlined = (content: string) => `data:image/png;base64,${Buffer.from(content).toString("base64")}`;

test("folder names with a `%` aren't decoded", () =>
  withProject({ "100%/entry.ts": style, "100%/images/a.png": "own" }, async (dir) => {
    expect(await buildCss(dir, join(dir, "100%/entry.ts"))).toContain(inlined("own"));
  }));

test("a file of `publicDir` with the same path doesn't win", () =>
  withProject(
    { "src/entry.ts": style, "src/images/a.png": "own", "src/public/images/a.png": "public" },
    async (dir) => {
      expect(await buildCss(join(dir, "src"), join(dir, "src/entry.ts"))).toContain(inlined("own"));
    },
  ));

test("a reused plugin instance resolves the urls for another root", () =>
  withProject({ "src/entry.ts": style, "src/images/a.png": "own" }, async (dir) => {
    const plugin = vitePlugin();
    for (const root of [dir, join(dir, "src")]) {
      expect(await buildCss(root, join(dir, "src/entry.ts"), plugin)).toContain(inlined("own"));
    }
  }));
