import vitePlugin from "../src/index";
import { describe, test, expect } from "vitest";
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
