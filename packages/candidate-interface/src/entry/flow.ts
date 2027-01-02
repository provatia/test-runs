/**
 * The way of a candidate through the pages: what the interface asks of the
 * assessment platform, and the page each answer leads to. It knows no
 * element and no language; `app.ts` shows the pages it gives. This module
 * takes the access code; the steps that follow an accepted one are
 * `accepted-code/flow.ts`, loaded with the pages they lead to.
 *
 * Each step a candidate takes shows a page for whatever the assessment
 * platform answers, and none rejects. One that starts aborts the one before,
 * whose answer would lead away from its page.
 *
 * The entry token is kept in the tab's session storage, for a reload, until the
 * tab has no more use for it.
 */
import type {
  Answer,
  CandidateEntry,
  EndedEntryToken,
  Entered,
} from "@provatia/platform-client";
import type { AttemptLeft } from "@provatia/player";

import { isInSafeExamBrowser } from "../page/safe-exam-browser.ts";
import { CODE_SYMBOLS, symbolsOf } from "../page/symbols.ts";
import type { EntryRefusal, ResultView, TurnRefusal, View } from "./views.ts";

export const ENTRY_TOKEN_KEY = "provatia-entry-token";

export type Endpoints = typeof import("./api.ts");

/** The steps that follow an accepted access code. */
type EnteredFlow = typeof import("./accepted-code/flow.ts");

interface FlowOptions {
  readonly endpoints: Endpoints;
  /**
   * Loads the player and answers whether it has loaded; asked again, it
   * loads one that has not, and never rejects.
   */
  readonly loadPlayer: () => Promise<boolean>;
  /**
   * Loads the steps that follow an accepted access code, once, and answers
   * them, or `undefined` where they did not load; never rejects.
   */
  readonly loadEntered: () => Promise<EnteredFlow | undefined>;
  /**
   * Calls `due` once `milliseconds` have passed while the page is shown, or
   * when it is shown again or the device comes online; returns a function
   * that calls it off.
   */
  readonly schedule: (milliseconds: number, due: () => void) => () => void;
  /** Where the entry token is kept. */
  readonly storage: Pick<Storage, "getItem" | "removeItem" | "setItem">;
  /**
   * Shows `view`, to a candidate whose PNP document asks for
   * `interfaceLanguages`; none when no candidate is known.
   */
  readonly show: (view: View, interfaceLanguages: readonly string[]) => void;
}

/** Where the candidates of one tab are on their way, which every step takes. */
export interface Way {
  readonly options: FlowOptions;
  /** Aborts the requests of the operation that runs. */
  operation: AbortController;
  /** The page shown. */
  view: View;
  /** The entry of the candidate, or how its token ended, as last read. */
  entry: CandidateEntry | EndedEntryToken | undefined;
  /**
   * The results shown, and the entry token that opens a review of them,
   * which the tab no longer keeps unless the candidate awaits another
   * attempt: a reload asks for the access code.
   */
  released:
    { readonly entryToken: string; readonly view: ResultView } | undefined;
  /**
   * Whether another access code was opened in the tab while it holds the entry,
   * which its candidate has not read yet.
   */
  isOtherCodeOpened?: boolean;
  /**
   * Has the player of the attempt shown leave it, which is over, and answers
   * what of its answers may not have been saved; `undefined` without a player.
   * The pages of an accepted code give it as they load.
   */
  leaveAttempt?: () => Promise<AttemptLeft | undefined>;
  /** How often in a row what the page asks for was not answered. */
  unanswered?: number;
  /** When the page last took the attempt again, by its own clock. */
  takenAgainAt?: number;
  /** How often in a row it lost the attempt soon after that. */
  losses?: number;
  /**
   * Whether the candidate has pressed a key or a control since the page last
   * lost the attempt.
   */
  hasActed?: boolean;
  /**
   * The page whose candidate session token was refused last, and what takes
   * the attempt again for it, after a pause unless `isAtOnce`.
   */
  retaking?: {
    readonly view: View;
    readonly signal: AbortSignal;
    readonly isAtOnce: boolean;
  };
}

/** The way of the candidates of a tab that has shown no page yet. */
export function wayOf(options: FlowOptions): Way {
  return {
    options,
    operation: new AbortController(),
    view: { page: "reading" },
    entry: undefined,
    released: undefined,
  };
}

/** Why the assessment platform refused an access code, as `refused` says. */
export function refusalOf(
  refused: Answer<unknown> & { readonly ok: false },
): EntryRefusal {
  const { problem } = refused;
  switch (problem?.code) {
    case "unknown_access_code":
    case "invalid_request":
      return { reason: "unknownCode" };
    case "entry_withdrawn":
      return { reason: "withdrawn" };
    case "attempt_limit_reached":
      return { reason: "noAttemptLeft" };
    case "attempt_terminated":
      return { reason: "terminated" };
    case "examination_not_open":
      return problem.opens_at === undefined
        ? { reason: "unavailable" }
        : {
            reason: "notOpen",
            opensAt: problem.opens_at,
            room: problem.room,
          };
    case "entry_moved":
      return problem.examination_title === undefined ||
        problem.opens_at === undefined
        ? { reason: "unavailable" }
        : {
            reason: "moved",
            title: problem.examination_title,
            opensAt: problem.opens_at,
          };
    case "safe_exam_browser_required":
      if (problem.configuration === undefined) {
        return { reason: "otherVersion" };
      }
      return isInSafeExamBrowser()
        ? { reason: "otherConfiguration" }
        : {
            reason: "safeExamBrowser",
            // Safe Exam Browser opens `sebs://` as `https://`, and `seb://`
            // as `http://` (developer page "Integration").
            opening: problem.configuration.replace(/^http/, "seb"),
          };
    default:
      return { reason: "unavailable" };
  }
}

/** Starts an operation, whose requests the signal returned aborts. */
export function begin(way: Way): AbortSignal {
  way.operation.abort();
  way.operation = new AbortController();
  return way.operation.signal;
}

export function show(way: Way, view: View): void {
  way.view = view;
  way.options.show(view, way.entry?.interface_languages ?? []);
}

/** Shows `view`, for which the tab needs its entry token no more. */
export function leave(way: Way, view: View): void {
  way.options.storage.removeItem(ENTRY_TOKEN_KEY);
  show(way, view);
}

/**
 * Shows the entry page, which says why the last access code was not taken
 * if `refusal` does. The next one may be that of another candidate.
 */
export function ask(way: Way, refusal?: EntryRefusal): void {
  way.entry = undefined;
  way.released = undefined;
  way.isOtherCodeOpened = false;
  show(way, { page: "entry", refusal });
}

/**
 * Asks for the access code again, as the entry token is not known any more, or
 * for `refusal`. What the device holds of an attempt stays, for the attempt taken
 * again.
 */
export function askAnew(
  way: Way,
  refusal: EntryRefusal = { reason: "unknownToken" },
): void {
  way.options.storage.removeItem(ENTRY_TOKEN_KEY);
  ask(way, refusal);
}

/**
 * The longest that a page waits before it asks again for files that did not
 * load. Chosen, not measured.
 */
const LONGEST_FILE_WAIT_MILLISECONDS = 30_000;

/**
 * Calls `ask` after a wait before files that did not load are asked for again.
 * The waits are spread, since every page of a room may ask.
 */
export function askLater(way: Way, ask: () => void): void {
  way.options.schedule(Math.random() * LONGEST_FILE_WAIT_MILLISECONDS, ask);
}

/**
 * Takes `step` once the steps that follow an accepted access code have
 * loaded. Where they do not, it says that the page could not be loaded, and
 * asks for them again, since the time of an open attempt runs meanwhile.
 */
async function goOn(
  way: Way,
  signal: AbortSignal,
  step: (steps: EnteredFlow) => Promise<void> | void,
): Promise<void> {
  const steps = await way.options.loadEntered();
  if (signal.aborted) {
    return;
  }
  if (steps === undefined) {
    show(way, { page: "unanswered" });
    askLater(way, () => {
      if (!signal.aborted) {
        void goOn(way, signal, step);
      }
    });
  } else {
    await step(steps);
  }
}

/**
 * Shows the page of `entry`, whose token is `entryToken`, or of how the
 * token ended, and goes on.
 */
export async function follow(
  way: Way,
  entryToken: string,
  entry: CandidateEntry | EndedEntryToken,
  signal: AbortSignal,
): Promise<void> {
  way.entry = entry;
  await goOn(way, signal, (steps) => steps.showEntry(way, entryToken, signal));
}

/**
 * Reads the entry of `entryToken` and shows its page, or the page of how
 * the token ended; and reads it again where it is not answered for.
 */
export async function read(
  way: Way,
  entryToken: string,
  signal: AbortSignal,
): Promise<void> {
  const answer = await way.options.endpoints.follow(
    entryToken,
    undefined,
    signal,
  );
  if (signal.aborted) {
    return;
  }
  if (answer.ok) {
    await follow(way, entryToken, answer.value, signal);
  } else if (answer.status === 401) {
    askAnew(way);
  } else {
    await goOn(way, signal, (steps) => steps.askOn(way, entryToken, signal));
  }
}

/**
 * Says on the entry page when the turn of `accessCode` begins that `refusal`
 * names, which is told by what loads with the steps of an entry, and follows
 * it.
 */
async function tellTurn(
  way: Way,
  accessCode: string,
  refusal: TurnRefusal,
  signal: AbortSignal,
): Promise<void> {
  const steps = await way.options.loadEntered();
  if (!signal.aborted) {
    ask(way, steps === undefined ? { reason: "unavailable" } : refusal);
    void steps?.followOpening(way, accessCode, refusal.opensAt, signal);
  }
}

/**
 * Shows what the assessment platform answered to `accessCode`, and goes on
 * with the entry where it accepted it.
 */
export async function goOnWith(
  way: Way,
  accessCode: string,
  entered: Answer<Entered>,
  signal: AbortSignal,
): Promise<void> {
  if (signal.aborted) {
    return;
  }
  if (!entered.ok) {
    const refusal = refusalOf(entered);
    if ("opensAt" in refusal) {
      await tellTurn(way, accessCode, refusal, signal);
    } else {
      ask(way, refusal);
    }
    return;
  }
  const { candidate_entry: entry, entry_token: entryToken } = entered.value;
  way.options.storage.setItem(ENTRY_TOKEN_KEY, entryToken);
  await follow(way, entryToken, entry, signal);
}

/**
 * Enters with `typed`, what the candidate typed on the entry page. A code that
 * is being checked, as one that Enter follows, is not sent again: the platform
 * may take the later request first, whose entry token the other then replaces.
 */
export async function enter(way: Way, typed: string): Promise<void> {
  const accessCode = symbolsOf(typed);
  if (way.view.page === "entry" && way.view.entering === accessCode) {
    return;
  }
  const signal = begin(way);
  const missing = CODE_SYMBOLS - accessCode.length;
  if (missing > 0) {
    ask(way, { reason: "incomplete", missing });
    return;
  }
  show(way, { page: "entry", refusal: undefined, entering: accessCode });
  // The steps of the entry load while its code is checked.
  void way.options.loadEntered();
  const entered = await way.options.endpoints.enter(accessCode, signal);
  await goOnWith(way, accessCode, entered, signal);
}

/**
 * Shows the page of the entry the tab holds a token of, if it holds one, or
 * else enters with `typed`, the access code the page was opened with, if any.
 */
export async function start(way: Way, typed = ""): Promise<void> {
  const signal = begin(way);
  const entryToken = way.options.storage.getItem(ENTRY_TOKEN_KEY);
  if (entryToken === null && typed !== "") {
    await enter(way, typed);
  } else if (entryToken === null) {
    ask(way);
  } else {
    // The steps of the entry load while it is read.
    void way.options.loadEntered();
    await read(way, entryToken, signal);
  }
}

/** Asks again for the page the assessment platform did not answer for. */
export async function retry(way: Way): Promise<void> {
  show(way, { page: "reading" });
  await start(way);
}
