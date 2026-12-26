import {
  chromium,
  everyEngine,
  webkit,
} from "@provatia/browser-testing/vitest-browser";
import { defineConfig } from "vitest/config";

// The unit tests; those of screens and components render into a DOM, so
// every test runs in Chromium, and the small copy of a photo, which each
// engine makes in its own way, in all three. The other directories hold
// Playwright's.
export default defineConfig({
  test: {
    // A screen that loads a part of the interface shows it 300 ms after the
    // part arrives, React's throttle of a Suspense boundary's reveal: the
    // first screen of a file took 318 to 339 ms in 59 runs at load averages
    // of 17 to 31 on 10 cores, of which some 40 ms grows with the load, and
    // over the default second under a heavier one. The code of a large part
    // came after more than 3 s at load averages of 28 to 36: a test whose
    // screen needs one imports it in `beforeAll`. The slowest test took
    // 3.7 s at a load average of 23, half of what one may take.
    expect: { poll: { timeout: 3_000 } },
    testTimeout: 7_500,
    projects: [
      {
        test: {
          name: "unit",
          setupFiles: ["test/unit/console.ts", "test/unit/requests.ts"],
          include: ["test/unit/**/*.test.{ts,tsx}"],
          browser: chromium(),
        },
      },
      {
        test: {
          name: "photos",
          include: ["test/photos/*.test.ts"],
          browser: everyEngine(),
        },
      },
      // A recording made in one browser is played in the other: in WebKit
      // on macOS, as Safari plays it. WebKit for Linux, which no browser
      // docs/player.md serves is built on, plays through GStreamer, which
      // finds no length in a WebM written without one.
      ...(process.platform === "darwin"
        ? [
            {
              test: {
                name: "recordings",
                include: ["test/unit/components/recordings.test.tsx"],
                browser: webkit(),
              },
            },
          ]
        : []),
    ],
  },
});
