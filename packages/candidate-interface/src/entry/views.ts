/**
 * The pages a candidate may be shown, and what each holds: what the flow
 * gives and the pages draw, without an element or a text.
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
  RankOfEntry,
} from "@provatia/platform-client";

/** Why the entry page asks for an access code again. */
export type EntryRefusal =
  | {
      readonly reason:
        | "unknownCode"
        | "withdrawn"
        | "noAttemptLeft"
        | "terminated"
        | "unavailable";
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
      /** When the candidate may enter, an RFC 3339 time. */
      readonly opensAt: string;
      /** The room they sit in, where they have one. */
      readonly room: string | undefined;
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
  /** The entry, or how its token ended, as last read, if it was. */
  readonly entry: CandidateEntry | EndedEntryToken | undefined;
  /** When the attempt ended, where the page showed it. */
  readonly endedAt?: string;
  /**
   * Where the result is released as the attempt is completed: the result,
   * once it is read, or `"awaited"` until then.
   */
  readonly result?: ReleasedResult | "awaited";
  /** The result the candidate keeps or cancels, until they choose. */
  readonly choice?: CandidateResult;
  /** What the candidate chose. */
  readonly chosen?: Choice;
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

/** The view of the page `Page`. */
export type ViewOf<Page extends View["page"]> = Extract<
  View,
  { readonly page: Page }
>;

/** The page of a candidate whose code is accepted. */
export type EnteredView = Extract<
  View,
  {
    readonly page:
      | "attempt"
      | "end"
      | "report"
      | "result"
      | "review"
      | "serviceSuspended"
      | "start"
      | "waiting";
  }
>;
