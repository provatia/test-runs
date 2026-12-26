import { chromium } from "@provatia/browser-testing/vitest-browser";
import { MANAGEMENT_COMMANDS } from "@provatia/kernel-testing/commands";
import { TEST_WAITS } from "@provatia/kernel-testing/waits";
import {
  defineConfig,
  type TestProjectInlineConfiguration,
} from "vitest/config";

/**
 * The suites: tests against a scripted stand-in for the kernel, and tests
 * against a running kernel, which `test/kernel/setup.ts` prepares.
 */
const SUITES = [
  { name: "scripted", include: ["test/*.test.ts"], globalSetup: [] },
  {
    name: "kernel",
    include: ["test/kernel/*.test.ts"],
    globalSetup: ["test/kernel/setup.ts"],
  },
];

/** How many sequences of steps the property of the network draws. */
const sequences = Number(process.env["PROVATIA_TEST_SEQUENCES"] ?? 500);

// Each suite runs in Node.js, which has no DOM, and in Chromium, a page on
// an origin other than the kernel's.
export default defineConfig({
  test: {
    // The longest test of these suites waits 5 s for a store that never
    // answers, and took 6.5 s at a load of 18 on 10 processors, within the
    // timeout of TEST_WAITS.
    ...TEST_WAITS,
    projects: SUITES.flatMap(
      ({ name, include, globalSetup }): TestProjectInlineConfiguration[] => [
        {
          test: {
            name: `${name} node`,
            include,
            globalSetup,
            provide: { environment: "node", sequences },
          },
        },
        {
          test: {
            name: `${name} browser`,
            include,
            globalSetup,
            provide: { environment: "browser", sequences },
            browser: { ...chromium(), commands: MANAGEMENT_COMMANDS },
          },
        },
      ],
    ),
  },
});
