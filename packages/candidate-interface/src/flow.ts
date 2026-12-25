/**
 * The way of a candidate through the pages: what the interface asks of the
 * assessment platform, and the page each answer leads to. It knows no
 * element and no language; `app.ts` shows the pages it gives. This module
 * takes the access code; the steps that follow an accepted one are
 * `accepted-code/flow.ts`, loaded with the pages they lead to.
 *
 * The entry token is kept in the tab's session storage, which a reload
 * keeps and a new tab or a restarted browser does not, until the tab has no
 * more use for it.
 */
import type {
  Answer,
  AttemptAccess,
  CandidateEntry,
  CandidateReport,
  CandidateResult,
  CandidatesRead,
  Choice,
  EndedEntryToken,
  Entered,
  RankOfEntry,
} from "@provatia/platform-client";
import type { PositionChange } from "@provatia/player";

/** The key of the entry token in the storage. */
export const ENTRY_TOKEN_KEY = "provatia-entry-token";

/** The symbols of an access code. */
export const CODE_SYMBOLS = 12;

/** The symbols of `typed`, without the spaces and hyphens that group them. */
export function symbolsOf(typed: string): string {
  return typed.replace(/[^0-9a-z]/gi, "").toUpperCase();
}

/**
 * `symbols` in the groups of four in which an access code and the number of
 * a score report are printed.
 */
export function grouped(symbols: string): string {
  return symbols.replace(/.{4}(?=.)/g, "$& ");
}

/** Why the entry page asks for an access code again. */
export type EntryRefusal =
  | {
      readonly reason:
        "unknownCode" | "withdrawn" | "noAttemptLeft" | "unavailable";
    }
  /** The entry token, not a code: 12 hours have passed since its issue. */
  | { readonly reason: "expired" }
  | {
      readonly reason: "incomplete";
      /** How many of the code's symbols are missing. */
      readonly missing: number;
    }
  | {
      readonly reason: "notOpen";
      /** When the examination opens, an RFC 3339 time. */
      readonly opensAt: string;
    }
  | {
      /** The entry was moved to another examination, which has its own code. */
      readonly reason: "moved";
      /** The title of that examination. */
      readonly title: string;
      /** When it opens, an RFC 3339 time. */
      readonly opensAt: string;
    }
  | {
      readonly reason: "safeExamBrowser";
      /**
       * The address that opens Safe Exam Browser with the examination's
       * configuration, under the scheme `sebs`, or `seb` for `http`.
       */
      readonly opening: string;
    };

/** Why a press of Start did not start the attempt. */
export type StartRefusal =
  /** The kernel refused what the examination starts attempts with. */
  | "notStarted"
  /** Every attempt of the examination is suspended until it is resumed. */
  | "suspended"
  /** The start code typed is not the one the invigilator announces. */
  | "startCodeWrong"
  /** The operator has suspended the organisation. */
  | "serviceSuspended"
  /** No coordinator has released the start code yet. */
  | "startCodeNotReleased"
  /** The assessment platform or the kernel did not answer. */
  | "unavailable";

/** How an attempt ended, or the examination with it. */
export type End = "ended" | "timeElapsed" | "terminated" | "over";

/** Where the candidate stands among those ranked, as they read it. */
export interface Standing {
  /** Their rank, once the examination is closed and they are ranked. */
  readonly rank?: RankOfEntry;
  /** When the rank is shown, before the close. */
  readonly rankGivenAt?: string;
  /** The label of the rank's cut, the rule it applies, where it has one. */
  readonly cutLabel?: string;
}

/** The row of an entry on its examination's score board. */
export interface BoardPlace {
  /** The entry's number. */
  readonly number: number;
  /** The examination, whose identifier the board's address holds. */
  readonly examination: string;
}

/** The row of `entry` on the score board, where its examination has one on. */
export function boardOf({
  entry_number: number,
  score_board: examination,
}: CandidateEntry): BoardPlace | undefined {
  return number === undefined || examination === undefined
    ? undefined
    : { number, examination };
}

/** A result released as its attempt was completed. */
export interface ReleasedResult extends Standing {
  readonly result: CandidateResult;
  /** Whether the candidate may review the attempt. */
  readonly isReviewable: boolean;
  /** The entry's row on the score board, if it has one. */
  readonly board?: BoardPlace | undefined;
}

/**
 * The page that says how an attempt ended, and, where the examination
 * offers it, the choice to keep or cancel its result.
 */
export interface EndView {
  readonly page: "end";
  /**
   * How the attempt ended; `undefined` where the page did not follow it, as
   * one opened with the access code again while the choice is open.
   */
  readonly end: End | undefined;
  /**
   * Whether every answer is known to be saved, as the player says once the
   * kernel has answered for the last of them.
   */
  readonly allSaved: boolean;
  /** What the candidate reads once the result is released, if it is known. */
  readonly candidatesRead: CandidatesRead | undefined;
  /**
   * Where the result is released as the attempt is completed: the result,
   * once it is read, or `"awaited"` until then.
   */
  readonly result?: ReleasedResult | "awaited";
  /** The result the candidate keeps or cancels, until they choose. */
  readonly choice?: CandidateResult;
  /** What the candidate chose. */
  readonly chosen?: Choice;
  /** Whether the examination is taken in Safe Exam Browser. */
  readonly inSafeExamBrowser?: boolean;
}

/** The result page. */
export interface ResultView extends Standing {
  readonly page: "result";
  /** The candidate's name. */
  readonly name: string;
  /** The results, each of a completed attempt. */
  readonly results: readonly CandidateResult[];
  /** Whether the candidate may review each attempt. */
  readonly isReviewable: boolean;
  /**
   * What was last asked for and could not be opened, if anything: the
   * attempt of a review, or the number of a score report.
   */
  readonly unopened: string | undefined;
  /** Whether that was for the suspension of the organisation. */
  readonly isSuspended?: boolean;
  /** The entry's row on the score board, if it has one. */
  readonly board?: BoardPlace | undefined;
}

/**
 * The request of a document with an entry token, which the page of the
 * report sends, so that the first load holds none of it.
 */
export type DocumentRequest = (
  entryToken: string,
  signal: AbortSignal,
) => Promise<Answer<Blob>>;

/** The page of a score report of the results shown. */
export interface ReportView {
  readonly page: "report";
  readonly report: CandidateReport;
  /**
   * The PDF document of the report, as `send` asks for it with the entry
   * token, or `undefined` where it was not downloaded.
   */
  readonly download: (send: DocumentRequest) => Promise<Blob | undefined>;
  /** Whether its PDF document was asked for and not downloaded. */
  readonly isDownloadFailed?: boolean;
}

/** The page a candidate is shown. */
export type View =
  | { readonly page: "reading" }
  | {
      readonly page: "entry";
      readonly refusal: EntryRefusal | undefined;
      /** Whether an access code is being checked. */
      readonly isEntering: boolean;
    }
  | {
      readonly page: "waiting";
      readonly entry: CandidateEntry;
      /** Whether the assessment platform left the last requests unanswered. */
      readonly isOffline: boolean;
      /** The released results of the entry's earlier attempts, if any. */
      readonly earlier?: ResultView;
    }
  | {
      readonly page: "start";
      readonly entry: CandidateEntry;
      /** The released results of the entry's earlier attempts, if any. */
      readonly earlier?: ResultView;
      /** Whether the assessment platform left the last requests unanswered. */
      readonly isOffline: boolean;
      /** Whether the attempt is being started. */
      readonly isStarting: boolean;
      /** Why the last press of Start did not start it, if it did not. */
      readonly refusal: StartRefusal | undefined;
      /** The start code typed, kept while the page is open. */
      readonly startCode?: string;
    }
  | { readonly page: "attempt"; readonly access: AttemptAccess }
  | { readonly page: "serviceSuspended" }
  | EndView
  | { readonly page: "closed"; readonly candidatesRead: CandidatesRead }
  | {
      readonly page:
        | "admissionOver"
        | "elsewhere"
        | "refused"
        | "unanswered"
        | "waitingElsewhere";
    }
  | ResultView
  | { readonly page: "review"; readonly access: AttemptAccess }
  | ReportView;

/** The requests of the candidate endpoints, as `api.ts` sends them. */
export type Endpoints = typeof import("./api.ts");

/** The steps that follow an accepted access code. */
type EnteredFlow = typeof import("./accepted-code/flow.ts");

/** What a flow is given. */
interface FlowOptions {
  readonly endpoints: Endpoints;
  /**
   * Loads the player and answers whether it has loaded; asked again, it
   * loads one that has not, and never rejects.
   */
  readonly loadPlayer: () => Promise<boolean>;
  /**
   * Loads the page and the document of a score report and answers whether
   * they have loaded, as `loadPlayer` does the player.
   */
  readonly loadReport: () => Promise<boolean>;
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

/**
 * Where the candidates of one tab are on their way, which `CandidateFlow`
 * and the steps of `accepted-code/flow.ts` share.
 */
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
  /** The steps that follow an accepted access code, once loaded. */
  entered: EnteredFlow | undefined;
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
    case "examination_not_open":
      return problem.opens_at === undefined
        ? { reason: "unavailable" }
        : { reason: "notOpen", opensAt: problem.opens_at };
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
      return problem.configuration === undefined
        ? { reason: "unavailable" }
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

/** Shows `view`. */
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
  show(way, { page: "entry", refusal, isEntering: false });
}

/**
 * Asks for the access code again, as the entry token has expired. What the
 * device holds of an attempt stays, for the attempt taken again.
 */
export function askAnew(way: Way): void {
  way.options.storage.removeItem(ENTRY_TOKEN_KEY);
  ask(way, { reason: "expired" });
}

/**
 * Shows the page of `entry`, whose token is `entryToken`, or of how the
 * token ended, and goes on, once the steps that follow an accepted access
 * code have loaded; or, where they do not, that the page could not be
 * loaded.
 */
export async function follow(
  way: Way,
  entryToken: string,
  entry: CandidateEntry | EndedEntryToken,
  signal: AbortSignal,
): Promise<void> {
  way.entry = entry;
  const entered = way.entered ?? (await way.options.loadEntered());
  if (signal.aborted) {
    return;
  }
  way.entered = entered;
  if (entered === undefined) {
    show(way, { page: "unanswered" });
  } else {
    await entered.showEntry(way, entryToken, signal);
  }
}

/**
 * Reads the entry of `entryToken` and shows its page, or the page of how
 * the token ended.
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
    show(way, { page: "unanswered" });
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
    ask(way, refusal);
    if ("opensAt" in refusal) {
      const steps = await way.options.loadEntered();
      void steps?.followOpening(way, accessCode, refusal.opensAt, signal);
    }
    return;
  }
  const { candidate_entry: entry, entry_token: entryToken } = entered.value;
  if (
    entry.state === "completed" &&
    entry.examination_state !== "closed" &&
    !entry.results_readable &&
    entry.result_choice !== "open"
  ) {
    // Until admission ends, the access code of a completed entry is
    // refused unless its result is released to the candidate, or awaits
    // their choice.
    way.entry = entry;
    show(way, { page: "admissionOver" });
    return;
  }
  way.options.storage.setItem(ENTRY_TOKEN_KEY, entryToken);
  await follow(way, entryToken, entry, signal);
}

/**
 * The way of the candidates of one tab. Each of its operations shows a page
 * for whatever the assessment platform answers, and none rejects. One that
 * starts aborts the one before, whose answer would lead away from its page.
 * Those after an accepted access code are those of `accepted-code/flow.ts`,
 * which have loaded by the time a page offers them.
 */
export class CandidateFlow {
  readonly #way: Way;

  constructor(options: FlowOptions) {
    this.#way = {
      options,
      operation: new AbortController(),
      view: { page: "reading" },
      entry: undefined,
      released: undefined,
      entered: undefined,
    };
  }

  /**
   * Shows the page of the entry the tab holds a token of, if it holds one, or
   * else enters with `typed`, the access code the page was opened with, if
   * any.
   */
  async start(typed = ""): Promise<void> {
    const way = this.#way;
    const signal = begin(way);
    const entryToken = way.options.storage.getItem(ENTRY_TOKEN_KEY);
    if (entryToken === null && typed !== "") {
      await this.enter(typed);
    } else if (entryToken === null) {
      ask(way);
    } else {
      // The steps of the entry load while it is read.
      void way.options.loadEntered();
      await read(way, entryToken, signal);
    }
  }

  /** The name of the organisation that holds the candidate's examination. */
  get organization(): string | undefined {
    return this.#way.entry?.organization_name;
  }

  /** Aborts every request, after which nothing is shown. */
  stop(): void {
    this.#way.operation.abort();
  }

  /** Goes back to the entry page. */
  ask(): void {
    begin(this.#way);
    ask(this.#way);
  }

  /** Enters with `typed`, what the candidate typed on the entry page. */
  async enter(typed: string): Promise<void> {
    const way = this.#way;
    const signal = begin(way);
    const accessCode = symbolsOf(typed);
    const missing = CODE_SYMBOLS - accessCode.length;
    if (missing > 0) {
      ask(way, { reason: "incomplete", missing });
      return;
    }
    show(way, { page: "entry", refusal: undefined, isEntering: true });
    const entered = await way.options.endpoints.enter(accessCode, signal);
    await goOnWith(way, accessCode, entered, signal);
  }

  /** Asks again for the page the assessment platform did not answer for. */
  async retry(): Promise<void> {
    show(this.#way, { page: "reading" });
    await this.start();
  }

  /**
   * Starts the attempt of the admitted entry shown on the start page, once
   * the player has loaded, so that no time runs on an attempt the page
   * cannot show.
   */
  async startAttempt(startCode?: string): Promise<void> {
    await this.#way.entered?.startAttempt(this.#way, startCode);
  }

  /**
   * Takes the attempt again once the kernel has refused its candidate
   * session token.
   */
  async retake(): Promise<void> {
    await this.#way.entered?.retake(this.#way);
  }

  /**
   * Shows how the attempt ended that `change` completed, with every answer
   * saved or not.
   */
  async complete(change: PositionChange, allSaved: boolean): Promise<void> {
    await this.#way.entered?.complete(this.#way, change, allSaved);
  }

  /**
   * Keeps or cancels the result offered, as `chosen` says, and then says
   * which, with the result where it is kept and released at once.
   */
  async choose(chosen: Choice): Promise<void> {
    await this.#way.entered?.choose(this.#way, chosen);
  }

  /** Opens the review of the attempt `attempt` of the results shown. */
  async review(attempt: string): Promise<void> {
    await this.#way.entered?.review(this.#way, attempt);
  }

  /** Opens the score report numbered `number` of the results shown. */
  async openReport(number: string): Promise<void> {
    await this.#way.entered?.openReport(this.#way, number);
  }

  /** Goes back from a review or a report to the results. */
  async showResults(): Promise<void> {
    await this.#way.entered?.showResults(this.#way);
  }
}
