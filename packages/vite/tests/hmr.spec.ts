import { describe, test, expect, vi } from "vitest";
import { cssOfFile, MONOREPO_ROOT_DIR, setupPlugin } from "./util/testUtil";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "fs/promises";
import { join, relative } from "path";

const VIRTUAL_PREFIX = "\0virtual:style-this:";
const ATOMIC_ENTRYPOINT_ID = `${VIRTUAL_PREFIX}__style_this_atomic_entrypoint.css`;

// like in real projects, sources live inside the cwd (pinned by `setupPlugin`), virtual module ids are relative to it
const createTempDir = () => mkdtemp(join(__dirname, ".tmp-hmr-"));
const virtualId = (file: string, ext: string) => `${VIRTUAL_PREFIX}${relative(MONOREPO_ROOT_DIR, file)}.${ext}`;

type FakeModule = { id: string; url: string; file: string; lastHMRTimestamp: number; importers: Set<FakeModule> };

const createModule = (id: string, importers: FakeModule[] = []): FakeModule => ({
  id,
  url: `/@id/__x00__${id.slice(1)}`,
  file: id,
  lastHMRTimestamp: 0,
  importers: new Set(importers),
});

const createEnvironment = (name: string, consumer: "client" | "server") => {
  const modules = new Map<string, FakeModule>();
  return {
    name,
    config: { consumer, server: { hmr: {} } },
    reloadModule: vi.fn(),
    hot: { send: vi.fn() },
    moduleGraph: {
      getModuleById: (id: string) => modules.get(id),
      getModulesByFile: (file: string) =>
        new Set([...modules.values()].filter((mod) => mod.file === file)),
      invalidateModule: vi.fn(),
    },
    /** Adds a source file with its virtual modules, the way vite would after loading it. */
    addSourceFile(file: string, atomic: boolean) {
      const source = createModule(file);
      modules.set(file, source);
      for (const ext of atomic ? ["css", "style-this.js"] : ["css"]) {
        const id = virtualId(file, ext);
        modules.set(id, createModule(id, [source]));
      }
      return source;
    },
    addModule(id: string) {
      const mod = createModule(id);
      modules.set(id, mod);
      return mod;
    },
  };
};

type Environment = ReturnType<typeof createEnvironment>;

const loadCode = async (plugin: Awaited<ReturnType<typeof setupPlugin>>, id: string) => {
  const result = await plugin.load(id);
  return typeof result === "string" ? result : (result?.code ?? "");
};

const transformFile = async (plugin: Awaited<ReturnType<typeof setupPlugin>>, filepath: string) =>
  plugin.transform(await readFile(filepath, "utf-8"), filepath);

const hotUpdate = (
  plugin: Awaited<ReturnType<typeof setupPlugin>>,
  environment: Environment,
  file: string,
  timestamp: number,
) =>
  (plugin.hotUpdate as Function).call(
    { environment },
    {
      file,
      type: "update",
      timestamp,
      modules: [...environment.moduleGraph.getModulesByFile(file)],
      read: () => readFile(file, "utf-8"),
    },
  ) as Promise<FakeModule[] | undefined>;

describe("HMR", () => {
  test("propagates transitive changes to all environments and the atomic entrypoint", async () => {
    const dir = await createTempDir();
    try {
      const a = join(dir, "a.ts");
      const b = join(dir, "b.tsx");
      const c = join(dir, "c.tsx");

      await writeFile(a, `export const color = "red";\n`);
      // b's own CSS does not use the import, only its export does
      await writeFile(
        b,
        `import { css } from "@style-this/core";
import { color } from "./a";

export const bStyle = css\`
  display: flex;
\`;

export const derivedColor = "dark" + color;
`,
      );
      await writeFile(
        c,
        `import { css } from "@style-this/core";
import { derivedColor } from "./b";

export const cStyle = css\`
  color: \${derivedColor};
\`;
`,
      );

      const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic: true, debug: false });

      const client = createEnvironment("client", "client");
      const ssr = createEnvironment("ssr", "server");
      (plugin.configureServer as Function)({ environments: { client, ssr } });

      // importer first, b's own transform must not drop the `b -> a` import registered by c
      const cAtomicId = virtualId(c, "style-this.js");
      const { code } = (await transformFile(plugin, c)) as { code: string };
      // the module graph has the virtual modules under the ids their imports resolve to
      const virtualImports = code.match(/virtual:style-this:[^"']+/g)!;
      expect(virtualImports.map((id) => plugin.resolveId(id, c)).sort()).toEqual([virtualId(c, "css"), cAtomicId]);
      expect(await loadCode(plugin, cAtomicId)).toMatch(/cStyle = "cStyle-\S+ \S+"/);
      await transformFile(plugin, b);
      await loadCode(plugin, virtualId(b, "style-this.js"));

      const initialEntrypoint = await loadCode(plugin, ATOMIC_ENTRYPOINT_ID);
      expect(initialEntrypoint).toContain("color: darkred");

      expect(plugin.getTransitiveImporters(a, []).sort()).toEqual([b, c].sort());

      for (const environment of [client, ssr]) {
        environment.addModule(a);
        environment.addSourceFile(b, true);
        environment.addSourceFile(c, true);
        environment.addModule(ATOMIC_ENTRYPOINT_ID);
      }

      await writeFile(a, `export const color = "blue";\n`);

      for (const environment of [client, ssr]) {
        const ids = (await hotUpdate(plugin, environment, a, 1))!.map((mod) => mod.id);
        expect(ids.sort()).toEqual([a, b, c, virtualId(b, "style-this.js"), cAtomicId].sort());
        // CSS modules are self-accepting, they are only invalidated and reloaded after transform
        expect(environment.moduleGraph.invalidateModule).toHaveBeenCalledWith(
          environment.moduleGraph.getModuleById(virtualId(c, "css")),
        );
      }

      // the entrypoint may be requested before the affected files are re-transformed
      expect(await loadCode(plugin, ATOMIC_ENTRYPOINT_ID)).not.toContain("color: darkblue");
      client.hot.send.mockClear();
      const timestampOf = (mod: FakeModule) => mod.lastHMRTimestamp;
      const importersBefore = [b, c].map((file) => timestampOf(client.moduleGraph.getModuleById(file)!));

      await transformFile(plugin, c);
      await transformFile(plugin, b);

      // the CSS module is sent to the client as an update of its own ...
      const cssModule = client.moduleGraph.getModuleById(virtualId(c, "css"))!;
      expect(client.hot.send).toHaveBeenCalledWith({
        type: "update",
        updates: [expect.objectContaining({ type: "js-update", path: cssModule.url, acceptedPath: cssModule.url })],
      });
      expect(ssr.hot.send).not.toHaveBeenCalled();
      // ... without marking its importers as HMR-updated, they would get fetched under a different URL than the
      // update payload (a duplicate module instance that solid-refresh never patches)
      expect(client.reloadModule).not.toHaveBeenCalled();
      expect([b, c].map((file) => timestampOf(client.moduleGraph.getModuleById(file)!))).toEqual(importersBefore);

      const cAtomic = await loadCode(plugin, cAtomicId);
      const [, atomicClass] = cAtomic.match(/cStyle = "cStyle-\S+ (\S+)"/)!;

      // once the atomic module resolves, the outdated entrypoint gets reloaded everywhere
      const clientEntrypoint = client.moduleGraph.getModuleById(ATOMIC_ENTRYPOINT_ID)!;
      await vi.waitFor(() =>
        expect(client.hot.send).toHaveBeenCalledWith({
          type: "update",
          updates: [expect.objectContaining({ path: clientEntrypoint.url })],
        }),
      );
      expect(client.reloadModule).not.toHaveBeenCalled();
      expect(ssr.moduleGraph.invalidateModule).toHaveBeenCalledWith(
        ssr.moduleGraph.getModuleById(ATOMIC_ENTRYPOINT_ID),
      );

      expect(await loadCode(plugin, ATOMIC_ENTRYPOINT_ID)).toContain(`.${atomicClass} { color: darkblue }`);
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }, 30000);

  test("invalidates query variants of the atomic entrypoint once new atomic CSS appears", async () => {
    const dir = await createTempDir();
    try {
      const a = join(dir, "a.tsx");
      const b = join(dir, "b.tsx");
      const source = (color: string) => `import { css } from "@style-this/core";

export const style = css\`
  color: ${color};
\`;
`;
      await writeFile(a, source("red"));
      await writeFile(b, source("blue"));

      const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic: true, debug: false });
      const client = createEnvironment("client", "client");
      const ssr = createEnvironment("ssr", "server");
      (plugin.configureServer as Function)({ environments: { client, ssr } });

      // e.g. SolidStart inlines SSR styles in dev with `import("<id>?inline")`, plugin.load is bound to the
      // (client) test context
      const inlineId = `${ATOMIC_ENTRYPOINT_ID}?inline`;
      const inlineModule = client.addModule(inlineId);
      const plainModule = client.addModule(ATOMIC_ENTRYPOINT_ID);

      await transformFile(plugin, a);
      await loadCode(plugin, virtualId(a, "style-this.js"));
      expect(await loadCode(plugin, inlineId)).not.toContain("color: blue");
      // a fresh plain variant must not hide the outdated inline one
      await transformFile(plugin, b);
      await loadCode(plugin, virtualId(b, "style-this.js"));
      expect(await loadCode(plugin, ATOMIC_ENTRYPOINT_ID)).toContain("color: blue");

      await vi.waitFor(() => expect(client.moduleGraph.invalidateModule).toHaveBeenCalledWith(inlineModule));
      // query variants aren't HMR-accepting, they are only invalidated
      expect(client.hot.send).not.toHaveBeenCalledWith({
        type: "update",
        updates: [expect.objectContaining({ path: inlineModule.url })],
      });
      expect(plainModule.lastHMRTimestamp).toBe(0);
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }, 30000);

  test("unresolvable imports report an error instead of crashing", async () => {
    const dir = await createTempDir();
    try {
      const file = join(dir, "a.tsx");
      await writeFile(
        file,
        `import { css } from "@style-this/core";
import { color } from "./missing";

export const style = css\`
  color: \${color};
\`;
`,
      );

      for (const atomic of [false, true]) {
        const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic, debug: false });
        await transformFile(plugin, file);
        await expect(plugin.load(virtualId(file, "css"))).rejects.toThrow("./missing");
      }
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }, 30000);

  for (const atomic of [false, true]) {
    test(`files gaining styles get their CSS evaluated (atomic: ${atomic})`, async () => {
      const dir = await createTempDir();
      try {
        const a = join(dir, "a.tsx");
        const b = join(dir, "b.ts");
        await writeFile(b, `export const color = "red";\n`);
        const unstyled = `import { color } from "./b";\n\nexport const value = color;\n`;
        const styled = (prop: string) => `import { css } from "@style-this/core";
import { color } from "./b";

export const value = color;

export const style = css\`
  ${prop}: \${value};
\`;
`;

        const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic, debug: false });
        const client = createEnvironment("client", "client");
        (plugin.configureServer as Function)({ environments: { client } });
        client.addModule(a);

        // fail fast instead of waiting for the plugin's 5 minute timeout
        const load = async (id: string) => {
          let timeout: NodeJS.Timeout | undefined;
          const result = await Promise.race([
            loadCode(plugin, id),
            new Promise<never>((_, reject) => {
              timeout = setTimeout(() => reject(new Error(`loading '${id}' timed out`)), 5000);
            }),
          ]).finally(() => clearTimeout(timeout));
          return result;
        };
        const cssOf = () => cssOfFile(load, relative(MONOREPO_ROOT_DIR, a), { atomic });

        let timestamp = 0;
        const edit = async (code: string) => {
          await writeFile(a, code);
          await hotUpdate(plugin, client, a, ++timestamp);
          return plugin.transform(code, a) as Promise<{ code: string } | undefined>;
        };

        await writeFile(a, unstyled);
        expect(await plugin.transform(unstyled, a)).toBeUndefined();

        const result = await edit(styled("color"));
        expect(result?.code).toContain(`virtual:style-this:${a}.css`);
        expect(await cssOf()).toMatch(/(^|[^-])color: red/);

        // losing and regaining styles
        expect(await edit(unstyled)).toBeUndefined();
        expect((await edit(styled("background-color")))?.code).toContain(`virtual:style-this:${a}.css`);
        const regained = await cssOf();
        expect(regained).toContain("background-color: red");
        expect(regained).not.toMatch(/(^|[^-])color: red/);
      } finally {
        await rm(dir, { recursive: true, force: true });
      }
    }, 30000);
  }

  test("files with the same name don't share cache entries", async () => {
    const dir = await createTempDir();
    try {
      const x = join(dir, "x", "index.tsx");
      const y = join(dir, "y", "index.tsx");
      await mkdir(join(dir, "x"));
      await mkdir(join(dir, "y"));
      const source = (color: string) => `import { css } from "@style-this/core";

export const style = css\`
  color: ${color};
\`;
`;
      await writeFile(x, source("red"));
      await writeFile(y, source("blue"));

      const plugin = await setupPlugin({ "@style-this/core": "" }, { atomic: false, debug: false });

      await transformFile(plugin, x);
      await transformFile(plugin, y);

      expect(await loadCode(plugin, virtualId(x, "css"))).toContain("color: red");
      expect(await loadCode(plugin, virtualId(y, "css"))).toContain("color: blue");
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }, 30000);
});
