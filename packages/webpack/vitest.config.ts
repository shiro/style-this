/// <reference types="vitest" />
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    server: {
      deps: {
        // loaded by Node like in production, the module runner would evaluate the compiler without support for
        // `import()` (of the evaluated node modules)
        external: [/\/packages\/core\/dist\//],
      },
    },
  },
});
