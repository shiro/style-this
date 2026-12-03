import { describe, it, beforeAll } from "vitest";
import { join } from "path";
import { runBuild, cleanBuildDir, assertBuildOutputMatchesSnapshot } from "../vitest.setup";

const EXAMPLE_DIR = join(import.meta.dirname, "../../vite-solid");
const BUILD_DIR = join(EXAMPLE_DIR, ".output");
const SNAPSHOT_DIR = join(import.meta.dirname, "__snapshots__/vite-solid");

// Exclude files that contain timestamps or build-specific metadata, the nitro runtime, bundled dependencies and
// compressed copies of snapshotted files
const EXCLUDE_PATTERNS = [
  "nitro.json",
  "public/_build/.vite",
  "public/*/*.br",
  "public/*/*.gz",
  "public/*/*/*.br",
  "public/*/*/*.gz",
  "server/chunks/nitro",
  "server/index.mjs",
  "server/index.mjs.map",
  "server/node_modules",
  "server/package.json",
];

describe("vite-solid", () => {
  describe("regular", () => {
    beforeAll(() => {
      cleanBuildDir(BUILD_DIR);
      runBuild(EXAMPLE_DIR, "pnpm build");
    });

    it("matches snapshot", async () => {
      await assertBuildOutputMatchesSnapshot(BUILD_DIR, join(SNAPSHOT_DIR, "regular"), EXCLUDE_PATTERNS);
    });
  });

  describe("atomic", () => {
    beforeAll(() => {
      cleanBuildDir(BUILD_DIR);
      runBuild(EXAMPLE_DIR, "pnpm build", { ATOMIC: "1" });
    });

    it("matches snapshot", async () => {
      await assertBuildOutputMatchesSnapshot(BUILD_DIR, join(SNAPSHOT_DIR, "atomic"), EXCLUDE_PATTERNS);
    });
  });
});
