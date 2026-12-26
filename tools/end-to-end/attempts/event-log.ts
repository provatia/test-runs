/**
 * A client following the tenant's event log, as `docs/kernel-api/events.md`
 * describes one: it reads after the position of the last event it
 * processed, each read waiting for the next event, and processes each event
 * it reads by recording it.
 */
import { apiCredential, kernelUrl } from "@provatia/kernel-testing/environment";
import { readEvents as readKernelEvents } from "@provatia/kernel-testing/event-log";
import { sendToKernel } from "@provatia/kernel-testing/requests";

/**
 * How long a read waits for an event, within the 60 s a request to the
 * kernel may take.
 */
const WAIT_SECONDS = 50;

/** Maximum number of events a read returns: the maximum the API allows. */
const MAX_PAGE_EVENTS = 100;

/** An event of the log, with the members the tests read. */
export interface LoggedEvent {
  readonly position: string;
  readonly type: string;
  readonly resource: { readonly type: string; readonly id?: string };
  readonly state: Readonly<Record<string, unknown>>;
}

/** A page of the log: its events and the position to read after next. */
interface EventPage {
  readonly data: readonly LoggedEvent[];
  readonly position: string;
}

/**
 * Reads the page of the log after `after`, or from its start without,
 * waiting up to `wait` seconds for an event when none follows.
 */
async function readPage(
  after: string | undefined,
  wait: number,
  signal?: AbortSignal,
): Promise<EventPage> {
  const query = new URLSearchParams({
    limit: String(MAX_PAGE_EVENTS),
    wait: String(wait),
  });
  if (after !== undefined) {
    query.set("after", after);
  }
  return (await sendToKernel(
    kernelUrl(),
    apiCredential(),
    "GET",
    `/v1/events?${query.toString()}`,
    undefined,
    signal,
  )) as unknown as EventPage;
}

/**
 * The events of the log after `after`, or from its start without, to its
 * end, and the position of the last.
 */
export async function readEvents(
  after?: string,
): Promise<{ events: LoggedEvent[]; position: string | undefined }> {
  const { events, position } = await readKernelEvents(
    kernelUrl(),
    apiCredential(),
    after,
  );
  return { events: events as LoggedEvent[], position };
}

/**
 * A client that follows the log from the position it is started at until it
 * is stopped, and records each event it processes, in the order read.
 */
export class EventLogFollower {
  /** The position the client started after, undefined for the log's start. */
  readonly start: string | undefined;
  readonly #processed: LoggedEvent[] = [];
  readonly #stopped = new AbortController();
  readonly #following: Promise<void>;
  #after: string | undefined;
  #failure: Error | undefined;

  constructor(after: string | undefined) {
    this.start = after;
    this.#after = after;
    this.#following = this.#follow().catch((error: unknown) => {
      this.#failure = error instanceof Error ? error : new Error(String(error));
    });
  }

  /** A client following the log from its end, as it stands now. */
  static async fromEnd(): Promise<EventLogFollower> {
    const { position } = await readEvents();
    return new EventLogFollower(position);
  }

  /**
   * The events processed so far, in the order read; throws the failure of
   * the read that stopped the client, if one did.
   */
  processed(): readonly LoggedEvent[] {
    if (this.#failure !== undefined) {
      throw this.#failure;
    }
    return this.#processed;
  }

  /** Stops following, and throws the failure of a read, if one failed. */
  async stop(): Promise<void> {
    this.#stopped.abort();
    await this.#following;
    this.processed();
  }

  /** Reads after the last event processed, each read waiting for one. */
  async #follow(): Promise<void> {
    for (;;) {
      let page: EventPage;
      try {
        page = await readPage(this.#after, WAIT_SECONDS, this.#stopped.signal);
      } catch (error) {
        if (this.#stopped.signal.aborted) {
          // Stopping abandons the read, whose events no test awaits.
          return;
        }
        throw error;
      }
      this.#processed.push(...page.data);
      this.#after = page.position;
    }
  }
}
