/**
 * The requests of the API a staff session makes. One that is refused because
 * the staff session has ended says so to the whole interface, which then asks
 * the staff member to sign in again
 * (`specs/platform/staff-interface/navigation` "Ended staff session"). One that
 * asks who the staff member is waits until they have said so, and is then sent
 * again as it was ("Confirmation where it is asked for"). A read for which the
 * assessment platform has no room is sent again when it says so ("Reads sent
 * again").
 */
import {
  type Answer,
  type ProblemCode,
  type RequestOptions,
  request as send,
  requestFile as sendForFile,
} from "@provatia/platform-client";

import { listenTo } from "../window-events.ts";

/** The event dispatched on the window as the staff session has ended. */
const SESSION_ENDED = "provatia-staff-session-ended";

/**
 * Asks the staff member who they are before they do `act`, or what they
 * pressed where it has no name, and resolves with whether they said so.
 */
type Asker = (act: string | undefined) => Promise<boolean>;

/** What asks the staff member, while a staff session is shown. */
let asker: Asker | undefined;

/**
 * How long after the first a read refused for want of room is still sent
 * again, in milliseconds. Chosen, not measured.
 */
const LONGEST_REPEATED_MILLISECONDS = 30_000;

/** Resolves after `milliseconds`, or as soon as `signal` aborts. */
function pause(
  milliseconds: number,
  signal: RequestInit["signal"],
): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, milliseconds);
    const abort = () => {
      clearTimeout(timer);
      resolve();
    };
    signal?.addEventListener("abort", abort, { once: true });
  });
}

/** Fetches as `fetch` does, and again as long as a 503 says when. */
async function fetchAgain(path: string, init: RequestInit): Promise<Response> {
  const end = Date.now() + LONGEST_REPEATED_MILLISECONDS;
  for (;;) {
    const response = await fetch(path, init);
    // No number where the refusal does not say, or a proxy names a date.
    const seconds = response.headers.get("retry-after") ?? "";
    const wait = Number.parseInt(seconds, 10) * 1000;
    if (
      response.status !== 503 ||
      Number.isNaN(wait) ||
      Date.now() + wait >= end
    ) {
      return response;
    }
    await pause(wait, init.signal);
    if (init.signal?.aborted) {
      return response;
    }
  }
}

/** The staff member whose screens the page shows. */
let shownTo: string | undefined;

/**
 * Has every request name the staff member `id`, whose screens the page shows
 * from now on. The assessment platform then refuses what was pressed there
 * once somebody else has signed in in another tab.
 */
export function sendFor(id: string): void {
  shownTo = id;
}

/**
 * `options` of a request by `method`, with whose screen it comes from. A read
 * may be sent again, and any other is sent once, since what it changes may
 * have changed.
 */
function ofScreen(method: string, options?: RequestOptions): RequestOptions {
  return {
    ...options,
    ...(method === "GET" ? { fetch: fetchAgain } : {}),
    ...(shownTo === undefined
      ? {}
      : { headers: { "provatia-staff-member": shownTo } }),
  };
}

/** Whether `answer` is a refusal with the code `code`. */
function isRefusedAs(answer: Answer<unknown>, code: ProblemCode): boolean {
  return !answer.ok && answer.problem?.code === code;
}

/**
 * Whether `answer` refused a request until the staff member says who they
 * are, which they were asked and did not.
 */
export function isUnconfirmed(answer: Answer<unknown>): boolean {
  return isRefusedAs(answer, "confirmation_required");
}

/** Tells the interface that the staff session has ended. */
export function endSession(): void {
  window.dispatchEvent(new Event(SESSION_ENDED));
}

/** Calls `listener` when the staff session has ended; returns its removal. */
export function onSessionEnded(listener: () => void): () => void {
  return listenTo([SESSION_ENDED], listener);
}

/** The answer to what `ask` sends, again where the first says why. */
async function answered<Value>(
  ask: () => Promise<Answer<Value>>,
  act?: string,
): Promise<Answer<Value>> {
  let answer = await ask();
  if (
    isRefusedAs(answer, "unauthenticated") &&
    // A confirmation and a change of password replace the staff session's
    // cookie, and refuse a request that was under way with the one before.
    (await send("GET", "/v1/me")).ok
  ) {
    answer = await ask();
  }
  if (isUnconfirmed(answer) && asker !== undefined) {
    try {
      if (await asker(act)) {
        answer = await ask();
      }
    } catch {
      // The question did not load, as when the network is gone.
      return { ok: false, status: 0, problem: undefined };
    }
  }
  if (isRefusedAs(answer, "unauthenticated")) {
    endSession();
  }
  return answer;
}

/** Has `ask` ask the staff member who they are; returns its removal. */
export function onConfirmationRequired(ask: Asker): () => void {
  asker = ask;
  return () => {
    asker = undefined;
  };
}

/**
 * The answer to a request of the API, as the platform client gives it. `act`
 * names what it does, for one that may ask who the staff member is.
 */
export async function request<Value>(
  method: Parameters<typeof send>[0],
  path: string,
  options?: Parameters<typeof send>[2],
  act?: string,
): Promise<Answer<Value>> {
  const sent = ofScreen(method, options);
  return answered(() => send<Value>(method, path, sent), act);
}

/**
 * The answer to a request of a file, as the platform client gives it, with
 * `act` as `request` takes it.
 */
export async function requestFile(
  method: Parameters<typeof sendForFile>[0],
  path: string,
  options?: Parameters<typeof sendForFile>[2],
  act?: string,
): Promise<Answer<Blob>> {
  const sent = ofScreen(method, options);
  return answered(() => sendForFile(method, path, sent), act);
}

/** A page of a list of the API. */
export interface Page<Value> {
  readonly data: readonly Value[];
  readonly next_cursor?: string;
}

/** `path` with the query parameter `name` set to `value`. */
export function withParameter(
  path: string,
  name: string,
  value: string,
): string {
  return `${path}${path.includes("?") ? "&" : "?"}${name}=${encodeURIComponent(value)}`;
}

/**
 * Reads every entry of the list `path`, a page after another, each once its
 * cursor is known. `onPage` is given the entries read so far. Answers with
 * them, or with the refusal of a page.
 */
export async function readEvery<Value>(
  path: string,
  {
    signal,
    onPage,
  }: {
    readonly signal?: AbortSignal;
    readonly onPage?: (entries: readonly Value[]) => void;
  } = {},
): Promise<Answer<readonly Value[]>> {
  const entries: Value[] = [];
  let cursor: string | undefined;
  do {
    const answer = await request<Page<Value>>(
      "GET",
      cursor === undefined ? path : withParameter(path, "cursor", cursor),
      signal === undefined ? {} : { signal },
    );
    if (!answer.ok) {
      return answer;
    }
    entries.push(...answer.value.data);
    cursor = answer.value.next_cursor;
    onPage?.([...entries]);
  } while (cursor !== undefined);
  return { ok: true, value: entries };
}
