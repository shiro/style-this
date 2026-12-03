/// <reference types="vitest" />
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // like the vite package: creating the first webpack compiler loads webpack's internals, which takes seconds
    // when the CPU is busy with the example builds of a full `pnpm test`
    testTimeout: 15000,
  },
});
