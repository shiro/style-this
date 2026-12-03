import vitePlugin from "../src/index";
import { CacheRegistry } from "../src/cacheRegistry";
import { createCssCacheEntry } from "@style-this/core/plugin";
import { afterEach, describe, test, expect, vi } from "vitest";
import type { UserConfig } from "vite";
import { getResolver, runConfigHook, setupPlugin } from "./util/testUtil";

describe("vite simple", () => {
  test("name", async () => {
    const { name } = vitePlugin();
    expect(name).toEqual("vite:style-this");
  });
});

test("transforms the extensions the compiler parses", async () => {
  const plugin = await setupPlugin(await getResolver());
  const code = `import { css } from "@style-this/core";\nexport const a = css\`color: red;\`;\n`;
  expect(await plugin.transform(code, "/app/a.cts")).toBeDefined();
  // matched a looser regex before, failed with an unknown extension error
  expect(await plugin.transform(code, "/app/a.mjsx")).toBeUndefined();
});

describe("options", () => {
  const code = `import { css } from "@style-this/core";\nexport const a = css\`color: red;\`;\n`;

  afterEach(() => {
    vi.useRealTimers();
  });

  test.each([
    ["a filter", /\.tsx$/, ["/app/a.tsx"]],
    ["any of the filters", [/\.tsx$/, (file: string) => file.endsWith(".styles.ts")], ["/app/a.tsx", "/app/a.styles.ts"]],
  ])("filter: files matching %s are transformed", async (_, filter, matching) => {
    const plugin = await setupPlugin(await getResolver(), { filter });
    for (const file of matching) expect(await plugin.transform(code, file)).toBeDefined();
    expect(await plugin.transform(code, "/app/a.ts")).toBeUndefined();
  });

  test("cssExtension names the virtual stylesheets", async () => {
    const plugin = await setupPlugin(await getResolver(), { cssExtension: "scss" });
    const result = await plugin.transform(code, "/app/a.tsx");
    expect(result?.code).toContain(`"virtual:style-this:/app/a.tsx.scss"`);

    const css = await plugin.load(plugin.resolveId("virtual:style-this:/app/a.tsx.scss", "/app/a.tsx")!);
    expect(css?.code).toContain("color: red");
  });

  test("loading a stylesheet that never resolves times out", async () => {
    const cacheRegistry = new CacheRegistry();
    cacheRegistry.setCssModule("/app/a.tsx.css", createCssCacheEntry(code));
    const plugin = await setupPlugin(await getResolver(), { cacheRegistry });

    vi.useFakeTimers();
    const load = plugin.load(plugin.resolveId("virtual:style-this:/app/a.tsx.css", "/app/a.tsx")!).catch((error) => error);
    await vi.advanceTimersByTimeAsync(5 * 60 * 1000);
    expect(await load).toMatchObject({ message: "CSS entry '/app/a.tsx.css' did not resolve within 5 minutes (timeout)" });
  });
});

describe("ssr", () => {
  test("@style-this/core is not externalized", async () => {
    const plugin = vitePlugin();
    const config: UserConfig = { ssr: { noExternal: "some-lib" } };
    await runConfigHook(plugin, config);
    expect(config.ssr?.noExternal).toEqual(["some-lib", "@style-this/core"]);

    const allConfig: UserConfig = { ssr: { noExternal: true } };
    await runConfigHook(plugin, allConfig);
    expect(allConfig.ssr?.noExternal).toBe(true);
  });
});
