import { chromiumWithMicrophone } from "@provatia/browser-testing/vitest-browser";
import { MANAGEMENT_COMMANDS } from "@provatia/kernel-testing/commands";
import { KERNEL_SETUP } from "@provatia/kernel-testing/setup";
import { TEST_WAITS } from "@provatia/kernel-testing/waits";
import { API_REPORT_COMMANDS } from "@provatia/player-testing/api-report-commands";
import { defineConfig } from "vitest/config";

import { ATTEMPT_COMMANDS } from "./test/kernel/attempt-commands.ts";

// The player runs in Chromium against a running kernel, on a page whose
// origin differs from the kernel's.
export default defineConfig({
  test: {
    ...TEST_WAITS,
    projects: [
      {
        test: {
          name: "kernel",
          include: ["test/kernel/*.test.ts"],
          // A test takes each step in turn at the pace of the computer: the
          // keyboard's journey through the 21 items of the sample test took
          // 9.4 s alone, and up to 41.1 s while runs of the simulations kept
          // the load at 26 to 34 on 10 processors, past Vitest's 15 s in a
          // browser.
          testTimeout: 90_000,
          globalSetup: [KERNEL_SETUP],
          setupFiles: ["test/kernel/ways-out.ts"],
          browser: {
            ...chromiumWithMicrophone(true),
            // Run in Node.js, which holds the API credential: a test in the
            // browser has only candidate session tokens; and which reads
            // the console of the sandboxed frames of portable custom
            // interactions.
            commands: {
              ...MANAGEMENT_COMMANDS,
              ...ATTEMPT_COMMANDS,
              ...API_REPORT_COMMANDS,
            },
          },
        },
      },
    ],
  },
});
