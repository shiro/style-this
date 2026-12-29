import { mkdtemp, readdir, readFile, realpath, rm, writeFile } from "fs/promises";
import { tmpdir } from "os";
import { basename, join } from "path";
import { expect, test } from "vitest";
import { build, type Plugin, type Rollup } from "vite";
import vitePlugin from "../src/index";

/** Starts a watch build of `entry.ts` in `root`. */
const watchBuild = async (root: string, plugins: Plugin[]) => {
  const watcher = (await build({
    root,
    configFile: false,
    logLevel: "silent",
    plugins,
    build: {
      watch: {},
      minify: false,
      rollupOptions: { input: join(root, "entry.ts"), external: ["@style-this/core"], preserveEntrySignatures: "strict" },
    },
  })) as Rollup.RollupWatcher;
  /** The CSS of the next build. */
  const nextBuild = () =>
    new Promise<string>((resolve, reject) => {
      const onEvent = async (event: Rollup.RollupWatcherEvent) => {
        if (event.code === "BUNDLE_END") await event.result.close();
        if (event.code !== "END" && event.code !== "ERROR") return;
        watcher.off("event", onEvent);
        if (event.code === "ERROR") return reject(event.error);
        const assets = join(root, "dist/assets");
        const cssFile = (await readdir(assets)).find((file) => file.endsWith(".css"));
        resolve(cssFile ? await readFile(join(assets, cssFile), "utf-8") : "");
      };
      watcher.on("event", onEvent);
    });
  return { watcher, nextBuild };
};

test.each([{ atomic: false }, { atomic: true }])(
  "watch builds evaluate changed styles and dependencies again (atomic: $atomic)",
  async ({ atomic }) => {
    const root = await realpath(await mkdtemp(join(tmpdir(), "style-this-build-watch-")));
    const write = (file: string, code: string) => writeFile(join(root, file), code);
    const entry = (width: string) => `import "@style-this/core/atomic";
import { css } from "@style-this/core";
import { color } from "./theme";

export const style = css\`
  color: \${color};
  width: ${width};
\`;
`;
    await write("theme.ts", `export const color = "red";\n`);
    await write("entry.ts", entry("1px"));

    const { watcher, nextBuild } = await watchBuild(root, [vitePlugin({ atomic })]);

    try {
      const first = await nextBuild();
      expect(first).toContain("color: red");
      expect(first).toContain("width: 1px");

      let next = nextBuild();
      await write("entry.ts", entry("2px"));
      expect(await next).toContain("width: 2px");

      // its import is compiled away, only the styles depend on it
      next = nextBuild();
      await write("theme.ts", `export const color = "green";\n`);
      expect(await next).toContain("color: green");
    } finally {
      await watcher.close();
      await rm(root, { recursive: true, force: true });
    }
  },
);

test("watch builds drop the atomic rules of changed and removed styles", async () => {
  const root = await realpath(await mkdtemp(join(tmpdir(), "style-this-build-watch-")));
  const write = (file: string, code: string) => writeFile(join(root, file), code);
  const styled = (css: string) => `import { css } from "@style-this/core";\nexport const style = css\`${css}\`;\n`;
  const entry = (...files: string[]) =>
    [`import "@style-this/core/atomic";`, ...files.map((file) => `export * as ${file} from "./${file}";`)].join("\n");
  await write("a.ts", styled("color: red; width: 1px;"));
  await write("b.ts", styled("color: red; height: 2px;"));
  await write("c.ts", styled("margin: 3px;"));
  await write("entry.ts", entry("a", "b", "c"));

  const { watcher, nextBuild } = await watchBuild(root, [vitePlugin({ atomic: true })]);
  const declarations = (css: string) => [...css.matchAll(/\{ ([a-z]+: \w+) \}/g)].map(([, rule]) => rule).sort();
  const edit = async (file: string, code: string) => {
    // the watcher ignores changes of a file within 50ms of its last one
    await new Promise((resolve) => setTimeout(resolve, 100));
    const next = nextBuild();
    await write(file, code);
    return declarations(await next);
  };

  try {
    expect(declarations(await nextBuild())).toEqual(["color: red", "height: 2px", "margin: 3px", "width: 1px"]);

    // changed, the other file still uses `color: red`
    expect(await edit("a.ts", styled("color: green; width: 1px;"))).toEqual([
      "color: green",
      "color: red",
      "height: 2px",
      "margin: 3px",
      "width: 1px",
    ]);
    expect(await edit("b.ts", styled("height: 2px;"))).toEqual([
      "color: green",
      "height: 2px",
      "margin: 3px",
      "width: 1px",
    ]);

    // all styles of a file removed
    expect(await edit("a.ts", "export const style = 1;\n")).toEqual(["height: 2px", "margin: 3px"]);

    // not imported anymore, and imported again without a change
    expect(await edit("entry.ts", entry("a", "b"))).toEqual(["height: 2px"]);
    expect(await edit("entry.ts", entry("a", "b", "c"))).toEqual(["height: 2px", "margin: 3px"]);
  } finally {
    await watcher.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("watch builds transform edited files once", async () => {
  const root = await realpath(await mkdtemp(join(tmpdir(), "style-this-build-watch-")));
  const write = (file: string, code: string) => writeFile(join(root, file), code);
  const styled = (color: string) =>
    `import { css } from "@style-this/core";\nexport const style = css\`color: ${color};\`;\n`;
  await write("a.ts", styled("red"));
  await write("b.ts", styled("red"));
  await write("entry.ts", `export * as a from "./a";\nexport * as b from "./b";\n`);

  let transformed: string[] = [];
  const recorder: Plugin = {
    name: "recorder",
    transform(_code, id) {
      if (id.startsWith(root)) transformed.push(basename(id));
    },
  };
  const { watcher, nextBuild } = await watchBuild(root, [vitePlugin(), recorder]);

  try {
    await nextBuild();
    for (const file of ["a.ts", "b.ts"]) {
      transformed = [];
      const next = nextBuild();
      await write(file, styled("green"));
      await next;
      expect(transformed).toEqual([file]);
    }
  } finally {
    await watcher.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("watch builds recover from declarations atomic mode can't order", async () => {
  const root = await realpath(await mkdtemp(join(tmpdir(), "style-this-build-watch-")));
  const entry = (css: string) =>
    writeFile(
      join(root, "entry.ts"),
      `import "@style-this/core/atomic";\nimport { css } from "@style-this/core";\nexport const style = css\`${css}\`;\n`,
    );
  await entry("border-top: var(--b); border-color: red;");

  const { watcher, nextBuild } = await watchBuild(root, [vitePlugin({ atomic: true })]);

  // follows the `ERROR` of a failed build
  const failedBuildEnd = new Promise<void>((resolve) =>
    watcher.on("event", (event) => void (event.code === "END" && resolve())),
  );
  let save: ReturnType<typeof setInterval> | undefined;

  try {
    await expect(nextBuild()).rejects.toThrow("'border-color' can't override the 'border-top' before it");
    await failedBuildEnd;

    const next = nextBuild();
    // saved until it's noticed, the files of the failed build may not be watched yet
    watcher.on("change", () => clearInterval(save));
    save = setInterval(() => void entry("border-color: red; border-top: var(--b);"), 200);
    expect(await next).toContain("border-color: red");
  } finally {
    clearInterval(save);
    await watcher.close();
    await rm(root, { recursive: true, force: true });
  }
});
