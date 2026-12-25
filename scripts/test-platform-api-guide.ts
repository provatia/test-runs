/**
 * Runs every shell block of the assessment platform's API guide,
 * docs/platform-api/*.md, in one shell against a running kernel and the
 * assessment platform this script serves, and fails when a block prints
 * other than the output its page shows after it. docs/platform-api/README.md
 * states what the commands need.
 */
import { freePort } from "../tools/browser-testing/src/ports.ts";
import {
  createAdministrator,
  startPlatform,
} from "../tools/platform-testing/src/platform.ts";
import { runGuide } from "./lib/guide.ts";

const port = String(await freePort());
const stop = await startPlatform(port);
try {
  await runGuide("docs/platform-api", {
    PROVATIA_PLATFORM_URL: `http://127.0.0.1:${port}`,
    PROVATIA_INVITATION_LINK: createAdministrator(
      "rina@example.org",
      "Rina Halim",
    ),
  });
} finally {
  await stop();
}
