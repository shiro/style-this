import { expect, test } from "vitest";
import { DefaultImport } from "../src/index";
import { evaluateProgramBothModes, evaluateProgramWithMode, getResolver, resetRandom, setupPlugin } from "./util/testUtil";

// fixture dirs with an `entry.tsx`, snapshotted in both modes to `<dir>/out/{default,atomic}`
test.each<[string, Record<string, unknown>?]>([
  ["basic-1"],
  ["basic-2"],
  ["atomic-media-query-1"],
  ["atomic-multiline-1"],
  ["atomic-global-1"],
  ["atomic-prefixes-1"],
  ["styled-merge-solid-1"],
  ["styled-merge-react-1"],
  ["expressions-3"],
  ["expressions-4"],
  ["hoisted-names-1"],
  ["extra-class-1"],
  ["extra-class-edge-cases"],
  ["styled-extra-class-react-1"],
  ["styled-components-react-1"],
  ["styled-components-react-aliased-imports"],
  ["styled-components-solid-1"],
  ["styled-components-solid-aliased-imports"],
  ["edge-cases-unused-css-import"],
  ["edge-cases-dollar-names"],
  ["edge-cases-imports-without-values"],
  ["edge-cases-css-escapes"],
  ["edge-cases-unclosed-css"],
  // ignored values throw when they're evaluated, aliased, default and mixed with a non-ignored import
  ["ignored-imports-1", { ignoredImports: { "./lib": ["track", DefaultImport], "./browser": true } }],
])("%s", async (fixture, options) => {
  await evaluateProgramBothModes(`${__dirname}/${fixture}`, "entry.tsx", await getResolver(), options);
});

// preprocessor stylesheets are emitted as written, `//` comments and all. Default mode only, atomic mode
// parses the CSS of a block and doesn't support preprocessor syntax
test("edge-cases-unclosed-css-scss", async () => {
  resetRandom();
  const plugin = await setupPlugin(await getResolver(), { cssExtension: "scss", atomic: false });
  await evaluateProgramWithMode(`${__dirname}/edge-cases-unclosed-css-scss`, "entry.tsx", plugin, "default");
});

test("basic-invalid-program", async () => {
  await expect(
    evaluateProgramBothModes(`${__dirname}/basic-invalid-program`, "entry.tsx", await getResolver()),
  ).rejects.toThrow("failed to parse program");
});
