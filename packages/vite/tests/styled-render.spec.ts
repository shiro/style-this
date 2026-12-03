import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { createServer, type Plugin, type ViteDevServer } from "vite";
import solidPlugin from "vite-plugin-solid";
import { mergeStyles } from "@style-this/core";
import vitePlugin from "../src/index";

// executes the generated styled components (dev SSR) and asserts on the rendered HTML
const root = `${__dirname}/styled-render`;

type Fixture = Record<string, unknown> & {
  render: (component: unknown, props?: Record<string, unknown>) => string;
};

const frameworks = [
  {
    name: "react",
    classProp: "className",
    ref: { current: "sentinel" },
    plugins: (): Plugin[] => [],
  },
  {
    name: "solid",
    classProp: "class",
    ref: (element: unknown) => element,
    plugins: (): Plugin[] => [solidPlugin({ ssr: true, solid: { hydratable: false } })],
  },
] as const;

const attributes = (html: string) => {
  const tag = html.match(/^<\w+([^>]*)>/)![1];
  // Solid's SSR spread (`ssrElement`) appends a space to `class`
  return Object.fromEntries(
    [...tag.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, name === "class" ? value.trimEnd() : value]),
  );
};

const styleOf = (html: string) =>
  Object.fromEntries(
    (attributes(html).style ?? "")
      .split(";")
      .filter((declaration) => declaration.trim())
      .map((declaration) => declaration.split(":").map((part) => part.trim())),
  );

describe.each([false, true])("atomic: %s", (atomic) => {
  describe.each(frameworks)("$name", ({ name, classProp, ref, plugins }) => {
    let server: ViteDevServer;
    let fixture: Fixture;

    beforeAll(async () => {
      server = await createServer({
        root,
        configFile: false,
        logLevel: "silent",
        plugins: [vitePlugin({ atomic }) as Plugin, ...plugins()],
        esbuild: name === "react" ? { jsx: "automatic" } : undefined,
        server: { middlewareMode: true, ws: false },
      });
      fixture = (await server.ssrLoadModule(`/${name}.tsx`)) as Fixture;
    });

    afterAll(() => server?.close());

    const classesOf = (...components: unknown[]) => {
      const classes = components.map(String);
      return atomic ? mergeStyles(...classes) : classes.join(" ");
    };

    test("own class, without a user class", () => {
      const { render, Base } = fixture;
      expect(attributes(render(Base)).class).toBe(String(Base));
    });

    test("extended components merge the base, extension and user classes in order", () => {
      const { render, Base, Extended, override } = fixture;
      const html = render(Extended, { [classProp]: override });

      expect(attributes(html).class).toBe(classesOf(Base, Extended, override));
    });

    test.runIf(atomic)("extension's padding and user's background atomic classes win", () => {
      const { render, Extended, override } = fixture;
      const html = render(Extended, { [classProp]: override });

      const isOverridden = (c: string) => /^(p|bg)-/.test(c);
      expect(attributes(html).class.split(" ").filter(isOverridden)).toEqual(
        [Extended, override].map((c) => String(c).split(" ").find(isOverridden)),
      );
    });

    test("styleProps become CSS variables merged with the user style, not attributes", () => {
      const { render, Box } = fixture;
      const html = render(Box, {
        styleProps: { size: 10, color: "red" },
        title: "t",
        style: { "margin-top": "1px" },
        [classProp]: "user",
      });

      expect(html.toLowerCase()).not.toContain("styleprops");
      expect(attributes(html).class).toBe(classesOf(Box, "user"));
      expect(Object.values(styleOf(html))).toEqual(["10", "red", "0.5", "1px"]);
      expect(Object.keys(styleOf(html))).toEqual([
        expect.stringMatching(/^--var1-/),
        expect.stringMatching(/^--var2-/),
        expect.stringMatching(/^--var3-/),
        "margin-top",
      ]);
    });

    test.runIf(name === "solid")("a CSS string user style is appended to the CSS variables", () => {
      const { render, Box } = fixture;
      const html = render(Box, { styleProps: { size: 2, color: "red" }, style: "margin-top: 1px" });

      expect(Object.values(styleOf(html))).toEqual(["2", "red", "1", "1px"]);
    });

    test("components wrapping styled components with styleProps get both components' CSS variables", () => {
      const { render, Box, OuterBox } = fixture;
      const html = render(OuterBox, { styleProps: { size: 3, color: "green", gap: 4 } });

      expect(html.toLowerCase()).not.toContain("styleprops");
      expect(attributes(html).class).toBe(classesOf(Box, OuterBox));
      const style = styleOf(html);
      expect(Object.keys(style)).toHaveLength(4);
      expect(Object.values(style).sort()).toEqual(["1", "3", "4", "green"]);
    });

    test("custom components receive styleProps, the style variables and the ref", () => {
      const { render, StyledProbe } = fixture;
      const html = render(StyledProbe, { styleProps: { tone: "blue" }, ref });

      const attrs = attributes(html);
      expect(attrs["data-tone"]).toBe("blue");
      expect(attrs["data-ref"]).toBe("sentinel");
      expect(attrs.class).toBe(String(StyledProbe));
      expect(Object.values(styleOf(html))).toEqual(["blue"]);
    });
  });
});
