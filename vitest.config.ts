import { defineConfig } from "vitest/config";

// The tests of the repository's checks, of its ESLint configuration, of the
// generators of content and of the fixtures' media, of the measurement of the
// budgets, and of the judgement of the runs of `tools/end-to-end`, whose own
// tests Playwright runs; each other workspace package runs its own.
export default defineConfig({
  test: {
    include: [
      "scripts/test/*.test.ts",
      "content/test/*.test.ts",
      "conformance/test/*.test.ts",
      "performance/test/*.test.ts",
      "tools/end-to-end/test/*.test.ts",
    ],
    // Some start a compiler, which a busy computer does not do within the
    // 5 seconds that Vitest gives a test.
    testTimeout: 30_000,
  },
});
