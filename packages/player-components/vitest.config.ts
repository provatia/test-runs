import { globSync } from "node:fs";
import { basename } from "node:path";

import {
  chromium,
  chromiumRefusingAutoplay,
  chromiumWithMicrophone,
  everyEngine,
  firefoxWithoutSpeakers,
} from "@provatia/browser-testing/vitest-browser";
import { MANAGEMENT_COMMANDS } from "@provatia/kernel-testing/commands";
import { KERNEL_SETUP } from "@provatia/kernel-testing/setup";
import { TEST_WAITS } from "@provatia/kernel-testing/waits";
import { API_REPORT_COMMANDS } from "@provatia/player-testing/api-report-commands";
import { FRAME_FIELD_COMMANDS } from "@provatia/player-testing/frame-fields";
import { defineConfig } from "vitest/config";

import { FRAME_STYLE_COMMANDS } from "./test/portable-custom/frame-styles.ts";
import { STAND_IN_COMMANDS } from "./test/portable-custom/stand-ins.ts";

// The components need a DOM, so every test runs in a browser: against content
// written in the test, in the engine of each browser that the player promises,
// and in Chromium against portable custom interactions loaded from stand-ins of
// the kernel and of an unrelated origin, against the rendering fixtures of the
// conformance suite, and against a running kernel, on a page whose origin
// differs from the kernel's.
export default defineConfig({
  test: {
    ...TEST_WAITS,
    projects: [
      {
        test: {
          name: "unit",
          include: ["test/unit/**/*.test.ts"],
          setupFiles: ["test/focused-page.ts", "test/safari-tab.ts"],
          browser: everyEngine(),
        },
      },
      {
        test: {
          name: "formulas",
          include: ["test/formulas/*.test.ts"],
          browser: everyEngine(),
        },
      },
      {
        test: {
          name: "portable-custom",
          include: ["test/portable-custom/*.test.ts"],
          browser: {
            ...chromium(),
            commands: {
              ...STAND_IN_COMMANDS,
              ...API_REPORT_COMMANDS,
              ...FRAME_STYLE_COMMANDS,
            },
          },
          // The stand-ins record the requests of every frame of the page,
          // which a test reads as its own.
          fileParallelism: false,
        },
      },
      {
        test: {
          name: "recording",
          include: ["test/recording/*.test.ts"],
          exclude: [
            "test/recording/microphone-refused.test.ts",
            "test/recording/page-without-microphone.test.ts",
          ],
          browser: {
            ...chromiumWithMicrophone(true),
            commands: STAND_IN_COMMANDS,
          },
          // The stand-ins record the requests of every frame of the page.
          fileParallelism: false,
        },
      },
      // Files of one project may share a page, and a press in it lets it start
      // media in each file after.
      ...globSync("test/autoplay-refused/*.test.ts", {
        cwd: import.meta.dirname,
      }).map((file) => ({
        test: {
          name: `autoplay-refused-${basename(file, ".test.ts")}`,
          include: [file],
          browser: chromiumRefusingAutoplay(),
        },
      })),
      {
        test: {
          name: "without-speakers",
          include: ["test/without-speakers/*.test.ts"],
          browser: firefoxWithoutSpeakers(),
        },
      },
      {
        test: {
          name: "microphone-refused",
          include: ["test/recording/microphone-refused.test.ts"],
          browser: chromiumWithMicrophone(false),
        },
      },
      {
        // A page whose permissions policy allows the microphone to no
        // origin, which Chromium alone reads.
        test: {
          name: "page-without-microphone",
          include: ["test/recording/page-without-microphone.test.ts"],
          browser: chromium(),
        },
        server: { headers: { "Permissions-Policy": "microphone=()" } },
      },
      {
        test: {
          name: "rendering",
          include: ["test/rendering/*.test.ts"],
          browser: {
            ...chromium(),
            commands: { ...STAND_IN_COMMANDS, ...FRAME_FIELD_COMMANDS },
          },
        },
      },
      {
        test: {
          name: "kernel",
          include: ["test/kernel/*.test.ts"],
          globalSetup: [KERNEL_SETUP],
          browser: { ...chromium(), commands: MANAGEMENT_COMMANDS },
        },
      },
    ],
  },
});
