/** A tenant's event log, read to its end as `docs/kernel-api/events.md` describes. */
import { sendToKernel } from "./requests.ts";

/** Maximum number of events a read returns: the maximum the API allows. */
const MAX_PAGE_EVENTS = 100;

/**
 * The events of the log of the kernel at `baseUrl` after `after`, or from
 * its start without, read a page at a time without waiting, until a page
 * returns none, and the position of the last.
 */
export async function readEvents(
  baseUrl: string,
  bearerToken: string,
  after?: string,
): Promise<{ events: unknown[]; position: string | undefined }> {
  const events: unknown[] = [];
  let position = after;
  for (;;) {
    const query = new URLSearchParams({ limit: String(MAX_PAGE_EVENTS) });
    if (position !== undefined) {
      query.set("after", position);
    }
    const page = await sendToKernel(
      baseUrl,
      bearerToken,
      "GET",
      `/v1/events?${query.toString()}`,
    );
    const data = page["data"] as unknown[];
    if (data.length === 0) {
      return { events, position };
    }
    events.push(...data);
    position = page["position"] as string;
  }
}
