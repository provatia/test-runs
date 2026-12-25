/**
 * Holds each waiting request of the input open while nothing it waits for
 * changes, and fails when one fails or returns well before its wait ends.
 */
import http from "k6/http";

import { ADDRESSES, INPUT, type Waits } from "./script-input.ts";

export { handleSummary } from "./summary.ts";

const WAITS = JSON.parse(open(INPUT)) as Waits;

// One virtual user holds every request in one batch, since each virtual user
// costs a JavaScript runtime of its own.
export const options = {
  batch: WAITS.requests.length,
  batchPerHost: WAITS.requests.length,
  thresholds: {
    http_req_failed: ["rate==0"],
    http_req_duration: [`min>=${String((WAITS.seconds - 5) * 1000)}`],
  },
  summaryTrendStats: ["min", "max"],
};

export default function (): void {
  http.batch(
    WAITS.requests.map(({ path, bearerToken }) => ({
      method: "GET",
      url: `${ADDRESSES[WAITS.service]}${path}`,
      params: {
        headers: { Authorization: `Bearer ${bearerToken}` },
        timeout: `${String(WAITS.seconds + 30)}s`,
      },
    })),
  );
}
