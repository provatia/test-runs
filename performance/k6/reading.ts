/**
 * Keeps the reads of the input open without a pause: each is sent again as
 * soon as it is answered, whatever the answer.
 */
import http from "k6/http";
import { Counter } from "k6/metrics";

import { ADDRESSES, INPUT, type Reads } from "./script-input.ts";

export { handleSummary } from "./summary.ts";

const READS = JSON.parse(open(INPUT)) as Reads;

/** The reads that got no turn (`platform/results` "Turns of reading results"). */
const READS_REFUSED = new Counter("reads_refused");

export const options = { discardResponseBodies: true };

async function keepOpen(path: string, until: number): Promise<void> {
  while (Date.now() < until) {
    const { status } = await http.asyncRequest(
      "GET",
      `${ADDRESSES.platform}${path}`,
      null,
      { headers: { Cookie: READS.cookie } },
    );
    READS_REFUSED.add(status === 503 ? 1 : 0);
  }
}

// One virtual user sends every request, since each virtual user costs a
// JavaScript runtime of its own.
export default async function (): Promise<void> {
  const until = Date.now() + READS.seconds * 1000;
  await Promise.all(READS.paths.map((path) => keepOpen(path, until)));
}
