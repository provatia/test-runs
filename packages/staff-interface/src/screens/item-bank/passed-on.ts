/** The sending of a file that the platform passes on to the kernel. */
import type { RequestOptions } from "@provatia/platform-client";

import { MINUTE_MILLISECONDS } from "../../time/units.ts";

/**
 * How `file` is sent where the answer comes once the kernel has it: it may
 * take 10 minutes to arrive at the platform (`body_too_slow`), and the
 * platform gives the kernel 10 more (`docs/platform.md`, "Limits"); 2 are left
 * for the answer.
 */
export function passedOn(
  file: NonNullable<RequestOptions["file"]>,
): Pick<RequestOptions, "file" | "timeoutMilliseconds"> {
  return { file, timeoutMilliseconds: 22 * MINUTE_MILLISECONDS };
}
