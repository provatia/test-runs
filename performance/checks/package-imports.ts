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

/** The packages imported at once. */
const PACKAGES = 4;

/**
 * Imports `archive`, and again after the kernel's `Retry-After` while the
 * others take their turns, `turns` times at most.
 */
async function importInTurn(
  credential: string,
  archive: Uint8Array<ArrayBuffer>,
  turns = PACKAGES,
): Promise<void> {
  try {
    await send(credential, "POST", "/v1/packages", archive);
  } catch (error) {
    if (
      turns === 1 ||
      !(error instanceof KernelRequestError && error.status === 503)
    ) {
      throw error;
    }
    await pause(error.retryAfterSeconds * 1000);
    await importInTurn(credential, archive, turns - 1);
  }
}

export const packageImports: Check = {
  environment: "kernel",
  async measure(short) {
    const { credential } = await prepareTenant();
    const media = { files: 12, bytes: short ? 10_000 : 10_000_000 };
    const imports = await Promise.allSettled(
      Array.from({ length: PACKAGES }, () =>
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
