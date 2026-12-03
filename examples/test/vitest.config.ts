/// <reference types="vitest" />
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    globals: true,
    // the examples are built in `beforeAll` hooks, concurrently across files, which takes well over the default 10s
    // when the CPU is busy
    hookTimeout: 120_000,
    setupFiles: ["./vitest.setup.ts"],
    snapshotFormat: {
      printBasicPrototype: false,
    },
  },
});
