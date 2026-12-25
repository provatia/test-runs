/**
 * `kernel/performance#Four packages imported at once`: an instance that
 * passed its memory limit would be ended, and fail the imports.
 */
import { setTimeout as pause } from "node:timers/promises";

import { KernelRequestError } from "@provatia/kernel-testing/requests";

import type { Check } from "../lib/check.ts";
import { usage } from "../lib/environment.ts";
import { generatedPackage } from "../lib/generated-test.ts";
import { prepareTenant, send, SMALL_TEST_ITEMS } from "../lib/kernel.ts";

/** What the kernel's `Retry-After` asks of an import its turn did not reach. */
const RETRY_AFTER_MILLISECONDS = 10_000;

/** Imports `archive`, again each time its turn did not come. */
async function importInTurn(
  credential: string,
  archive: Uint8Array<ArrayBuffer>,
): Promise<void> {
  for (;;) {
    try {
      await send(credential, "POST", "/v1/packages", archive);
      return;
    } catch (error) {
      if (!(error instanceof KernelRequestError && error.status === 503)) {
        throw error;
      }
    }
    await pause(RETRY_AFTER_MILLISECONDS);
  }
}

export const packageImports: Check = {
  environment: "kernel",
  async measure(short) {
    const { credential } = await prepareTenant();
    const media = { files: 12, bytes: short ? 10_000 : 10_000_000 };
    const imports = await Promise.allSettled(
      Array.from({ length: 4 }, () =>
        generatedPackage({ items: SMALL_TEST_ITEMS, media }),
      ).map((archive) => importInTurn(credential, archive)),
    );
    const refused = imports.filter(({ status }) => status === "rejected");
    const { mebibytes } = await usage("kernel-1");
    return [
      {
        of: "`kernel/performance#Four packages imported at once`",
        measured: `${String(imports.length - refused.length)} of ${String(imports.length)} accepted; the instance held at most ${mebibytes.toFixed(0)} MiB`,
        met: refused.length === 0,
      },
    ];
  },
};
