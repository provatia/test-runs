import { chromium } from "@provatia/browser-testing/vitest-browser";
import { TEST_WAITS } from "@provatia/kernel-testing/waits";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    ...TEST_WAITS,
    projects: [
      {
        test: {
          name: "unit",
          include: ["test/*.test.ts"],
        },
      },
      {
        test: {
          name: "kernel node",
          include: ["test/kernel/client.test.ts"],
          globalSetup: ["test/kernel/setup.ts"],
        },
      },
      // The assets of a delivery, loaded by Chromium from a page whose
      // origin differs from the kernel's, as a candidate's browser loads
      // them.
      {
        test: {
          name: "kernel browser",
          include: ["test/kernel/assets.test.ts"],
          globalSetup: ["test/kernel/setup.ts"],
          browser: chromium(),
        },
      },
    ],
  },
});
