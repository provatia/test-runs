/**
 * Serves the assessment platform, with the build of the staff interface,
 * on the port the Playwright configuration chose, and signs an
 * administrator in, whose staff session the tests of the screens share, and
 * who turns the photos of their organisation on.
 * Returns the teardown, which fails a run of every test that has not
 * requested each operation of the API from its screen.
 */
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runPort } from "@provatia/browser-testing/ports";
import { startPlatform } from "@provatia/platform-testing/platform";
import { enrolledAdministrator } from "@provatia/platform-testing/staff-members";
import {
  asStaff,
  signInForTests,
} from "@provatia/platform-testing/staff-session";

import { operationsNotOffered } from "./operations.ts";
import { DISPLAY_NAME, uniqueEmailAddress } from "./support.ts";

export default async function setup(): Promise<() => Promise<void>> {
  const directory = mkdtempSync(join(tmpdir(), "provatia-operations-"));
  process.env["PROVATIA_OPERATIONS_RECORD"] = join(directory, "record");
  const stop = await startPlatform(
    await runPort("PROVATIA_STAFF_INTERFACE_PORT"),
  );
  try {
    await signInForTests(
      await enrolledAdministrator(uniqueEmailAddress(), DISPLAY_NAME),
    );
    await asStaff("PATCH", "/v1/organization", { photo_retention_days: 365 });
  } catch (error) {
    await stop();
    throw error;
  }
  return async () => {
    await stop();
    const lacking = operationsNotOffered();
    rmSync(directory, { recursive: true });
    if (lacking.length > 0) {
      throw new Error(lacking.join("\n"));
    }
  };
}
