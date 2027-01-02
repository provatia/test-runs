/**
 * The pages a candidate may be shown, and what each holds: what the flow
 * gives and the pages draw, without an element or a text.
 */
import type {
  AttemptAccess,
  CandidateEntry,
  CandidateResult,
  CandidateResults,
  CandidatesRead,
  Choice,
  EndedEntryToken,
  ExaminationMovedTo,
} from "@provatia/platform-client";
import type { AttemptLeft } from "@provatia/player";

/** The entry that `read` holds, if it does not say how its token ended. */
export function entryOf(
  read: CandidateEntry | EndedEntryToken | undefined,
): CandidateEntry | undefined {
  return read === undefined || "ended" in read ? undefined : read;
}

/** A turn still to come, before which an access code is not taken. */
export type TurnRefusal =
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
    };

/** Why the entry page asks for an access code again. */
export type EntryRefusal =
  | TurnRefusal
  | {
      readonly reason:
        | "unknownCode"
        | "withdrawn"
        | "noAttemptLeft"
        | "terminated"
        | "unavailable"
        /** Safe Exam Browser is open with another configuration. */
        | "otherConfiguration"
        /** The examination lists no key of this version of the browser. */
        | "otherVersion";
    }
  /**
   * The entry token, not a code, is not known any more: 12 hours have passed
   * since its issue, or its candidate or the examination was deleted. The
   * platform does not say which.
   */
  | { readonly reason: "unknownToken" }
  | {
      readonly reason: "incomplete";
      /** How many of the code's symbols are missing. */
      readonly missing: number;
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
  /** The candidate has chosen no part that is open, and the test no other. */
  | "nothingPresented"
  /** The start code typed is not the one the invigilator announces. */
  | "startCodeWrong"
  /** The operator has suspended the organisation. */
  | "serviceSuspended"
  /** No coordinator has released the start code yet. */
  | "startCodeNotReleased"
  /** The assessment platform or the kernel did not answer. */
  | "unavailable";

/** How an attempt ended, or the examination with it. */
export type End =
  "ended" | "timeElapsed" | "terminated" | "cutShort" | "over" | "moved";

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

/** The result page. */
export interface ResultView {
  readonly page: "result";
  /** The candidate's name. */
  readonly name: string;
  /** The released results. */
  readonly read: CandidateResults;
  /** The attempt whose review was last asked for and could not be opened. */
  readonly unopened: string | undefined;
  /** Whether that was for the suspension of the organisation. */
  readonly isSuspended?: boolean | undefined;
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
  /**
   * The questions whose last change may not have been saved, where the attempt
   * ended while its page could not follow it.
   */
  readonly unconfirmed?: AttemptLeft["unconfirmed"];
  /** The entry, or how its token ended, as last read, if it was. */
  readonly entry: CandidateEntry | EndedEntryToken | undefined;
  /** Where the candidate goes on, where the move of their entry ended it. */
  readonly movedTo?: ExaminationMovedTo;
  /**
   * When the attempt ended: as its result says, or before that by the clock
   * of the platform, where the candidate ended it on this page.
   */
  readonly endedAt?: string | undefined;
  /**
   * Where the result is released as the attempt is completed: the results,
   * the last that of the attempt, once they are read, or `"awaited"` until
   * then.
   */
  readonly result?: ResultView | "awaited";
  /** The result the candidate keeps or cancels, until they choose. */
  readonly choice?: CandidateResult;
  /** The entity tag of that result as it is shown, on which they choose. */
  readonly tag?: string | undefined;
  /**
   * Why a choice they made before was not saved, if so: the result had
   * changed, or its scores were being computed again.
   */
  readonly unsaved?: "changed" | "scoredAgain";
  /** What the candidate chose, or that they cancelled after the close. */
  readonly chosen?: Choice | "tooLate";
}

/** The page a candidate is shown. */
export type View =
  | { readonly page: "reading" }
  | {
      readonly page: "entry";
      readonly refusal: EntryRefusal | undefined;
      /** The access code that is being checked, if one is. */
      readonly entering?: string;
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
  | {
      readonly page: "closed";
      readonly candidatesRead: CandidatesRead;
      /** Whether the entry has made an attempt. */
      readonly isTaken: boolean;
    }
  | {
      readonly page:
        "admissionOver" | "elsewhere" | "refused" | "waitingElsewhere";
    }
  | { readonly page: "unanswered" }
  | ResultView
  | { readonly page: "review"; readonly access: AttemptAccess };

/** The view of the page `Page`. */
export type ViewOf<Page extends View["page"]> = Extract<
  View,
  { readonly page: Page }
>;

/** The page of a candidate whose code is accepted. */
export type EnteredView = Exclude<
  View,
  { readonly page: "entry" | "reading" | "unanswered" }
>;
