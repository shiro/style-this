// Shared config, re-exported by every package's eslint.config.ts. Patterns are resolved relative to the
// package directory.
import js from "@eslint/js";
import { defineConfig, globalIgnores } from "eslint/config";
import ts from "typescript-eslint";
import vitest from "@vitest/eslint-plugin";

export default defineConfig([
  // Mirrors the tsconfig includes: test fixtures in `tests/<name>/` are intentionally odd code and generated snapshot
  // output, only shared test helpers in `tests/util/` are linted.
  globalIgnores([
    "dist/",
    "native/",
    "**/node_modules/",
    "**/__snapshots__/",
    "**/.next/",
    "tests/*/",
    "!tests/util/",
  ]),
  {
    files: ["**/*.{ts,tsx,js,mjs,cjs}"],
    plugins: { js, ts },
    extends: ["js/recommended", "ts/recommended"],
    rules: {
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_", caughtErrorsIgnorePattern: "^_" },
      ],
      "no-empty": ["error", { allowEmptyCatch: true }],
    },
  },
  {
    // `declare var` is the only way to declare globals
    files: ["**/*.d.ts"],
    rules: { "no-var": "off" },
  },
  {
    files: ["{src,tests}/**/*.{spec,test,test-d}.ts"],
    plugins: { vitest },
    rules: {
      ...vitest.configs.recommended.rules,
      "vitest/expect-expect": [
        "error",
        { assertFunctionNames: ["expect", "expectTypeOf", "assertType", "evaluateProgramBothModes*", "evaluateProgramWithMode"] },
      ],
      // vitest's `expect(value, message)`
      "vitest/valid-expect": ["error", { maxArgs: 2 }],
      // setup assertions in hooks fail the tests just like in a test body
      "vitest/no-standalone-expect": ["error", { additionalTestBlockFunctions: ["beforeEach", "beforeAll"] }],
      // "vitest/max-nested-describe": ["error", { max: 3 }],
    },
  },
  {
    // type tests: assertions are type-level (`@ts-expect-error`, bare JSX expressions), `{}` is "no props"
    files: ["**/*.test-d.ts"],
    rules: {
      "vitest/expect-expect": "off",
      "@typescript-eslint/ban-ts-comment": "off",
      "@typescript-eslint/no-unused-expressions": "off",
      "@typescript-eslint/no-empty-object-type": "off",
    },
  },
]);
