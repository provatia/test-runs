import { defineConfig } from "vitest/config";

// The tests of the repository's checks, of its ESLint configuration, of the
// generators of content and of the fixtures' media, of the measurement of the
// budgets, and of the requests the tools that prepare tests make; each other
// workspace package runs its own.
export default defineConfig({
  test: {
    include: [
      "scripts/test/*.test.ts",
      "content/test/*.test.ts",
      "conformance/test/*.test.ts",
      "performance/test/*.test.ts",
      "tools/kernel-testing/test/*.test.ts",
    ],
  },
});
