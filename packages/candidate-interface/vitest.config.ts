import { TEST_WAITS } from "@provatia/kernel-testing/waits";
import { defineConfig } from "vitest/config";

// The unit tests of the candidate interface, in Node.js: those of what its
// pages show run in a browser, against a kernel and the assessment platform
// (`playwright.config.ts`).
export default defineConfig({
  test: { ...TEST_WAITS, include: ["test/unit/**/*.test.ts"] },
});
