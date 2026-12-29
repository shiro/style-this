import { mkdtemp, readdir, readFile, realpath, rm, writeFile } from "fs/promises";
import { tmpdir } from "os";
import { join } from "path";
import { expect, test } from "vitest";
import { build, type Rollup } from "vite";
import vitePlugin from "../src/index";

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

    const watcher = (await build({
      root,
      configFile: false,
      logLevel: "silent",
      plugins: [vitePlugin({ atomic })],
      build: {
        watch: {},
        minify: false,
        rollupOptions: { input: join(root, "entry.ts"), external: ["@style-this/core"], preserveEntrySignatures: "strict" },
      },
    })) as Rollup.RollupWatcher;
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
