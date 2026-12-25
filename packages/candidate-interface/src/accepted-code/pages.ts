/**
 * The pages of a candidate whose access code is accepted: waiting, start,
 * the attempt, end, result, and review, loaded once a code is entered, so
 * that the entry page loads without them. What staff wrote, such as the
 * examination's title, is in a language nobody stated, which an empty
 * `lang` says.
 */
import {
  type AttemptAccess,
  type CandidateEntry,
  type CandidateOutcome,
  type CandidateResult,
  type Choice,
  type MarkerComment,
} from "@provatia/platform-client";
import type { PositionChange } from "@provatia/player";
import { DIALOG } from "@provatia/tokens/parts/dialog";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { moveFocus } from "@provatia/tokens/presses";
import { css, html, nothing, type TemplateResult } from "lit";

import { boardOf, type BoardPlace, type Standing } from "../flow.ts";
import { BOARD_STRINGS } from "../locales/board.ts";
import { COMMENT_STRINGS } from "../locales/comments.ts";
import type { Language, Locale, Strings } from "../locales/locale.ts";
import { messagePage, shownTime, type ViewOf } from "../pages.ts";
import { refusalNotice } from "../refusal-notice.ts";
import { VALUE_LIST_STYLES, valueList } from "../value-list.ts";
import { shownValue } from "../values.ts";

/** The module of the player, which the entry page does without. */
export type PlayerModule = typeof import("@provatia/player");

/** The strings of the player. */
export type PlayerLocale = Awaited<ReturnType<PlayerModule["loadLocale"]>>;

/**
 * The styles of these pages, which the interface adopts as they load. The
 * player fills the page below what stands above it; the header of a review stands above the player; and the
 * confirmation of a cancel floats over the page.
 */
export const STYLES = [
  FLOATING,
  DIALOG,
  VALUE_LIST_STYLES,
  css`
    main.attempt {
      display: flex;
      flex-direction: column;
      max-width: none;
      gap: 0;
      padding: 0;
      animation: none;
    }
    provatia-player {
      flex: 1;
      width: 100%;
      /* The words of an item break where its author has them break. */
      overflow-wrap: normal;
    }
    p a {
      color: inherit;
    }
    #result {
      display: grid;
      justify-items: start;
      width: 100%;
      gap: var(--provatia-semantic-space-gap-medium);
    }
    section {
      display: grid;
      justify-items: start;
      width: 100%;
      gap: var(--provatia-semantic-space-gap-medium);
    }
    section + section {
      margin-block-start: var(--provatia-semantic-space-gap-large);
    }
    .score {
      font-size: var(--provatia-semantic-font-size-score);
      font-weight: var(--provatia-semantic-font-weight-heading);
      letter-spacing: var(--provatia-semantic-font-tracking-score);
      line-height: var(--provatia-semantic-font-line-height-score);
    }
    @media (width < 40rem) {
      .score {
        font-size: min(
          var(--provatia-semantic-font-size-score),
          var(--provatia-semantic-size-score-on-phone)
        );
        letter-spacing: max(
          var(--provatia-semantic-font-tracking-score),
          calc(var(--provatia-semantic-size-score-on-phone) / -18)
        );
      }
    }
    .total {
      display: grid;
      gap: var(--provatia-semantic-space-gap-small);
    }
    .label {
      color: var(--provatia-semantic-color-text-muted);
      font-size: var(--provatia-semantic-font-size-small);
    }
    .comment {
      display: grid;
      width: 100%;
      gap: var(--provatia-semantic-space-gap-small);
    }
    .comment [lang] {
      overflow-wrap: anywhere;
      white-space: pre-wrap;
    }
    .values .of {
      font-size: var(--provatia-semantic-font-size-body);
    }
    .of {
      color: var(--provatia-semantic-color-text-muted);
      font-size: var(--provatia-semantic-font-size-question);
      font-weight: var(--provatia-semantic-font-weight-strong);
      letter-spacing: normal;
    }
    .choices {
      display: flex;
      flex-wrap: wrap;
      gap: var(--provatia-semantic-space-gap-medium);
    }
    .review {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      box-sizing: border-box;
      width: 100%;
      max-width: calc(
        var(--provatia-semantic-size-question) + 2 *
          var(--provatia-semantic-space-inset-region)
      );
      gap: var(--provatia-semantic-space-gap-small);
      margin-inline: auto;
      padding: var(--provatia-semantic-space-inset-region);
    }
  `,
];

/** The title of the page `view`, one of these, in `strings`. */
export function titleOf(
  strings: Strings,
  view: ViewOf<
    | "attempt"
    | "waiting"
    | "start"
    | "end"
    | "result"
    | "review"
    | "serviceSuspended"
  >,
): string {
  switch (view.page) {
    case "end":
      return view.end === undefined
        ? strings.result.title
        : strings.end[view.end];
    case "start":
      return strings.start.start;
    default:
      return strings[view.page].title;
  }
}

/** The address of the score board of `examination`, beside this page. */
function boardAddress(examination: string): string {
  return new URL(`board.html#${examination}`, document.baseURI).href;
}

/**
 * The entry's number, written without grouping, as the board writes it, and
 * a link to the score board it stands on.
 */
function boardRow(
  board: BoardPlace | undefined,
  language: Language,
): TemplateResult | typeof nothing {
  const words = BOARD_STRINGS[language];
  return board === undefined
    ? nothing
    : html`<p class="beside">${words.yourNumber(String(board.number))}</p>
        <a class="provatia-button" href=${boardAddress(board.examination)}>
          ${words.toBoard}
        </a>`;
}

/**
 * An outcome of a result: its value, and its maximum where it has one, or
 * that it awaits a mark. The first value of a result stands large, as the
 * score.
 */
function outcomeValue(
  { value, maximum }: CandidateOutcome,
  language: Language,
  strings: Strings["result"],
): TemplateResult {
  if (value === undefined) {
    return html`<span class="of">${strings.awaitsMark}</span>`;
  }
  const of =
    maximum == null
      ? nothing
      : html` <span class="of"
          >${strings.of(new Intl.NumberFormat(language).format(maximum))}</span
        >`;
  return html`${shownValue(value, language, strings)}${of}`;
}

/** The label of `outcome`, which staff wrote, or the locale's word. */
function outcomeLabel(
  { label }: CandidateOutcome,
  strings: Strings["result"],
): TemplateResult {
  return label === undefined
    ? html`${strings.score}`
    : html`<span lang="">${label}</span>`;
}

/** The outcomes of a result, the first as its score and the others below. */
function outcomesOf(
  outcomes: readonly CandidateOutcome[],
  language: Language,
  strings: Strings["result"],
): TemplateResult {
  const [first, ...others] = outcomes;
  return html`${
    first === undefined
      ? nothing
      : html`<div class="total">
          <p class="label">${outcomeLabel(first, strings)}</p>
          <p class=${first.value === undefined ? nothing : "score"}>
            ${outcomeValue(first, language, strings)}
          </p>
        </div>`
  }
  ${
    others.length === 0
      ? nothing
      : valueList(
          others.map((outcome) => [
            outcomeLabel(outcome, strings),
            outcomeValue(outcome, language, strings),
          ]),
        )
  }`;
}

/** The control that opens the review of an attempt. */
function reviewButton(
  strings: Strings["result"],
  onPress: () => void,
): TemplateResult {
  return html`<button class="provatia-button" @click=${onPress}>
    ${strings.review}
  </button>`;
}

/**
 * What the marker of a response wrote, as plain text with its line breaks,
 * and that its score was corrected since, where it was.
 */
function commentOf(
  { number, comment, score_corrected: isCorrected }: MarkerComment,
  language: Language,
): TemplateResult {
  const words = COMMENT_STRINGS[language];
  return html`<div class="comment">
    <p class="label">
      ${number === undefined ? words.comment : words.commentOn(String(number))}
    </p>
    <p lang="" dir="auto">${comment}</p>
    ${
      isCorrected
        ? html`<p class="beside">${words.correctedSince}</p>`
        : nothing
    }
  </div>`;
}

/**
 * A result: its outcomes, and that it may still change while a mark is
 * awaited.
 */
function resultOf(
  result: CandidateResult,
  language: Language,
  strings: Strings["result"],
): TemplateResult {
  return html`${outcomesOf(result.outcomes, language, strings)}
  ${
    result.status === "awaiting_marking"
      ? html`<p class="provatia-notice">${strings.awaitingMarks}</p>`
      : nothing
  }
  ${(result.marker_comments ?? []).map((comment) => commentOf(comment, language))}`;
}

/**
 * The candidate's rank among those ranked, with whether they are within
 * its cut, or when they read it.
 */
function rankOf(
  { rank, rankGivenAt, cutLabel }: Standing,
  language: Language,
  strings: Strings["result"],
): TemplateResult | typeof nothing {
  const number = new Intl.NumberFormat(language);
  if (rank !== undefined) {
    const cut =
      rank.cut === undefined || cutLabel === undefined
        ? nothing
        : html`<p>
              ${rank.cut.within ? strings.withinCut : strings.outsideCut}:
              <span lang="">${cutLabel}</span>
            </p>
            <p class="beside">${strings.cutRule}</p>`;
    return html`<p>
        ${strings.rank(number.format(rank.rank), number.format(rank.ranked))}
      </p>
      ${cut}`;
  }
  return rankGivenAt === undefined
    ? nothing
    : html`<p class="beside">
        ${strings.rankFrom(shownTime(rankGivenAt, language))}
      </p>`;
}

/** What the candidate of `entry` reads of their result, and when. */
function toldOfResult(
  { candidates_read: read, results_released: released }: CandidateEntry,
  { waiting }: Strings,
): string {
  return read === "nothing"
    ? waiting.resultTold
    : released === "at_completion"
      ? waiting.resultAtEnd
      : waiting.resultReleased;
}

/** What the controls beside a result do as the candidate presses them. */
export interface ResultActions {
  /** Opens the review of an attempt. */
  readonly onReview: (attempt: string) => void;
  /** Opens the score report of a number. */
  readonly onReport: (number: string) => void;
}

/**
 * The score report of `result`, or why it has none, where the examination
 * issues reports (`specs/platform/score-reports` "Report downloaded by its
 * candidate").
 */
function reportOf(
  { report_number: number, report_absence: absence }: CandidateResult,
  strings: Strings["result"],
  onReport: (number: string) => void,
): TemplateResult | typeof nothing {
  if (number !== undefined) {
    return html`<button
      class="provatia-button"
      @click=${() => {
        onReport(number);
      }}
    >
      ${strings.report}
    </button>`;
  }
  return absence === undefined
    ? nothing
    : html`<p class="beside">
        ${absence === "pending" ? strings.reportPending : strings.noReport}
      </p>`;
}

/**
 * The results of `view`, each with the control that opens its review, where
 * the examination allows one, and its score report where it has one; each
 * headed by its time on a page before another attempt, which `isBefore` says.
 */
function resultsOf(
  view: ViewOf<"result">,
  { language, strings }: Locale,
  { onReview, onReport }: ResultActions,
  isBefore = false,
): TemplateResult {
  const { results, isReviewable, unopened, isSuspended } = view;
  const words = strings.result;
  // The rank is that of one attempt, and one still to come that of the last.
  const ranked = view.rank?.attempt ?? results.at(-1)?.attempt;
  return html`${results.map((result) => {
    const { attempt } = result;
    const completed = shownTime(result.completed_at, language);
    return html`<section
      aria-labelledby=${isBefore ? `earlier-${attempt}` : nothing}
    >
      ${
        isBefore
          ? html`<h2 id="earlier-${attempt}">
              ${strings.waiting.earlier(completed)}
            </h2>`
          : nothing
      }
      ${resultOf(result, language, words)}
      ${attempt === ranked ? rankOf(view, language, words) : nothing}
      ${
        isBefore
          ? nothing
          : html`<p class="beside">${words.completedAt(completed)}</p>`
      }
      ${refusalNotice(
        unopened === attempt
          ? isSuspended === true
            ? strings.serviceSuspended.explanation
            : words.unavailable
          : unopened !== undefined && unopened === result.report_number
            ? words.reportUnavailable
            : undefined,
      )}
      ${
        isReviewable
          ? reviewButton(words, () => {
              onReview(attempt);
            })
          : nothing
      }
      ${reportOf(result, words, onReport)}
    </section>`;
  })}`;
}

/**
 * A page of the candidate of `entry`, who waits for an admission or, admitted,
 * to press Start: `heading`, `explanation`, the examination's title and the
 * candidate's `identity`, what they will read of their result, the results
 * of their `earlier` attempts, `action` if given, and `notice` while it holds.
 */
function standingPage(
  locale: Locale,
  [heading, explanation, identity]: readonly [string, string, string],
  { entry, earlier }: ViewOf<"waiting" | "start">,
  actions: ResultActions,
  notice: string | undefined,
  action: TemplateResult | typeof nothing = nothing,
): TemplateResult {
  const { language, strings } = locale;
  const board = boardOf(entry);
  return html`<h1 tabindex="-1" aria-describedby="explanation">${heading}</h1>
    <p id="explanation">${explanation}</p>
    <p class="beside">
      <span lang="">${entry.examination_title}</span><br />
      <span lang="">${entry.organization_name}</span><br />
      ${identity}
    </p>
    <p>${toldOfResult(entry, strings)}</p>
    ${
      board === undefined
        ? nothing
        : html`<p>
            ${BOARD_STRINGS[language].told(String(board.number))}
            <a href=${boardAddress(board.examination)}
              >${boardAddress(board.examination)}</a
            >
          </p>`
    }
    ${earlier === undefined ? nothing : resultsOf(earlier, locale, actions, true)}
    ${refusalNotice(notice)} ${action}`;
}

/** The waiting page, with the results of earlier attempts, if any. */
export function waitingPage(
  locale: Locale,
  view: ViewOf<"waiting">,
  actions: ResultActions,
): TemplateResult {
  const { waiting } = locale.strings;
  const { entry } = view;
  return standingPage(
    locale,
    [
      waiting.heading(entry.name),
      entry.attempt_open ? waiting.resumes : waiting.explanation,
      waiting.identity(entry.name, entry.reference),
    ],
    view,
    actions,
    view.isOffline ? waiting.offline : undefined,
  );
}

/**
 * The start page, on which the candidate checks their details and starts the
 * attempt with `onStart`, with the results of earlier attempts, if any;
 * where the examination asks for a start code, with the code typed beside
 * Start, which a refusal of it keeps and says what was wrong under. Where
 * the examination asks for a device check, Start is shown once the check
 * is taken.
 */
export function startPage(
  locale: Locale,
  view: ViewOf<"start">,
  onStart: (startCode?: string) => void,
  actions: ResultActions,
  playerLocale: PlayerLocale | undefined,
): TemplateResult {
  const { deviceCheck, serviceSuspended, start, unanswered, waiting } =
    locale.strings;
  const { entry, isOffline, isStarting, refusal } = view;
  // Where nobody admits the candidate, whoever gave the code is told.
  const words =
    entry.admitted_by === "automatic"
      ? { ...start, ...start.automatic }
      : { ...start, identity: waiting.identity };
  const isOfCode =
    refusal === "startCodeWrong" || refusal === "startCodeNotReleased";
  const refused =
    refusal === undefined || isOfCode
      ? undefined
      : refusal === "unavailable"
        ? unanswered.explanation
        : refusal === "serviceSuspended"
          ? serviceSuspended.explanation
          : words[refusal];
  const button = html`${refusalNotice(refused)}<button
      class="provatia-button"
      data-variant="primary"
      aria-disabled=${isStarting ? "true" : nothing}
      @click=${(event: MouseEvent) => {
        if (isStarting) {
          event.preventDefault();
        } else if (!entry.start_code && event.detail < 2) {
          // The second press of two may be meant for what stood here before,
          // the answer that passes the device check.
          onStart();
        }
      }}
    >
      ${start.start}
    </button>`;
  const action = entry.start_code
    ? html`<form
        novalidate
        @submit=${(event: SubmitEvent) => {
          event.preventDefault();
          if (!isStarting) {
            const form = event.currentTarget as HTMLFormElement;
            onStart(new FormData(form).get("start_code") as string);
          }
        }}
      >
        <div class="provatia-field">
          <label class="provatia-field-label" for="start-code">
            ${start.startCode}
          </label>
          <input
            class="provatia-field-control code"
            id="start-code"
            name="start_code"
            .value=${view.startCode ?? ""}
            autocapitalize="characters"
            autocomplete="off"
            autocorrect="off"
            enterkeyhint="go"
            spellcheck="false"
            aria-invalid=${isOfCode ? "true" : nothing}
            aria-describedby="start-code-description"
          />
          <p
            class=${isOfCode ? "provatia-field-error" : "provatia-field-description"}
            id="start-code-description"
            role="status"
          >
            ${isOfCode ? start[refusal] : start.announced}
          </p>
        </div>
        ${button}
      </form>`
    : button;
  return standingPage(
    locale,
    [
      start.heading(entry.name),
      start.explanation,
      words.identity(entry.name, entry.reference),
    ],
    view,
    actions,
    isOffline ? waiting.offline : undefined,
    entry.device_check === "none"
      ? action
      : html`<provatia-device-check
          .check=${entry.device_check}
          .words=${
            entry.admitted_by === "automatic"
              ? { ...deviceCheck, ...deviceCheck.automatic }
              : deviceCheck
          }
          .playerLocale=${playerLocale}
          >${action}</provatia-device-check
        >`,
  );
}

/** What the end page does as the candidate presses its controls. */
export interface EndActions {
  /** Opens the review of an attempt. */
  readonly onReview: (attempt: string) => void;
  /** Keeps or cancels the result offered. */
  readonly onChoose: (chosen: Choice) => void;
}

/**
 * Marks the choices around `control` as busy, until the page that answers
 * the choice replaces them, and answers whether they were busy already.
 */
function busy(control: Element): boolean {
  const choices = control.closest(".choices");
  const wasBusy = choices?.getAttribute("aria-busy") === "true";
  choices?.setAttribute("aria-busy", "true");
  for (const button of choices?.querySelectorAll("button") ?? []) {
    button.setAttribute("aria-disabled", "true");
  }
  return wasBusy;
}

/**
 * The choice to keep or cancel a result: both controls, of which Cancel
 * asks first, since it cannot be undone, in a modal alert dialog that says
 * what a cancel does and to which the focus moves; the dialog closes with
 * either of its controls, or with Escape, and the focus goes back to Cancel.
 * A choice made marks both busy.
 */
function choiceOf(
  words: Strings["choice"],
  onChoose: (chosen: Choice) => void,
): TemplateResult {
  return html`<p>${words.consequence}</p>
    <div class="choices">
      <button
        class="provatia-button"
        data-variant="primary"
        @click=${(event: Event) => {
          if (!busy(event.currentTarget as Element)) {
            onChoose("kept");
          }
        }}
      >
        ${words.keep}
      </button>
      <button
        class="provatia-button"
        aria-haspopup="dialog"
        @click=${(event: Event) => {
          const opener = event.currentTarget as Element;
          const dialog = opener.nextElementSibling;
          if (
            opener.getAttribute("aria-disabled") !== "true" &&
            dialog instanceof HTMLDialogElement
          ) {
            dialog.returnValue = "";
            moveFocus(() => {
              dialog.showModal();
            });
          }
        }}
      >
        ${words.cancel}
      </button>
      <dialog
        class="provatia-floating provatia-dialog"
        role="alertdialog"
        aria-labelledby="confirmation"
        aria-describedby="consequence"
        @close=${(event: Event) => {
          const dialog = event.currentTarget as HTMLDialogElement;
          if (dialog.returnValue !== "" && !busy(dialog)) {
            onChoose("cancelled");
          }
        }}
      >
        <form
          method="dialog"
          @submit=${(event: SubmitEvent) => {
            event.preventDefault();
            const dialog = (event.currentTarget as Element).closest("dialog");
            const { value } = event.submitter as HTMLButtonElement;
            moveFocus(() => {
              dialog?.close(value);
            });
          }}
        >
          <h2 id="confirmation" class="provatia-dialog-title">
            ${words.confirmation}
          </h2>
          <p id="consequence">${words.consequence}</p>
          <div class="provatia-dialog-actions">
            <button class="provatia-button" data-variant="primary" value="1">
              ${words.confirm}
            </button>
            <button class="provatia-button" value="" autofocus>
              ${words.back}
            </button>
          </div>
        </form>
      </dialog>
    </div>`;
}

/** What the end page says, without its link out of Safe Exam Browser. */
function endContent(
  { language, strings }: Locale,
  { end, allSaved, candidatesRead, result, choice, chosen }: ViewOf<"end">,
  actions: EndActions,
): TemplateResult {
  const words = strings.end;
  const said = [
    ...(allSaved || end === undefined ? [] : [words.savedKept]),
    ...(end === "terminated" ? [words.askWhy] : []),
    ...(chosen === undefined ? [] : [strings.choice[chosen]]),
  ];
  const heading =
    end === undefined
      ? strings.result.title
      : allSaved
        ? words.allSaved(words[end])
        : words[end];
  if (choice !== undefined) {
    return html`<h1 tabindex="-1" aria-describedby="explanation">${heading}</h1>
      <div class="explanation" id="explanation">
        ${said.map((explanation) => html`<p>${explanation}</p>`)}
        ${resultOf(choice, language, strings.result)}
      </div>
      ${choiceOf(strings.choice, actions.onChoose)}`;
  }
  if (result === undefined) {
    const next =
      candidatesRead === "nothing" ? words.toldLater : words.readLater;
    return messagePage(heading, [
      ...said,
      ...(chosen === "cancelled" ? [] : [next]),
    ]);
  }
  const { onReview } = actions;
  return html`<h1 tabindex="-1" aria-describedby="explanation">${heading}</h1>
    <div class="explanation" id="explanation">
      ${said.map((explanation) => html`<p>${explanation}</p>`)}
      ${
        result === "awaited"
          ? html`<p class="beside late">${strings.reading}</p>`
          : html`${resultOf(result.result, language, strings.result)}
            ${rankOf(result, language, strings.result)}`
      }
    </div>
    ${
      result !== "awaited" && result.isReviewable
        ? reviewButton(strings.result, () => {
            onReview(result.result.attempt);
          })
        : nothing
    }
    ${result === "awaited" ? nothing : boardRow(result.board, language)}`;
}

/**
 * The page that says how an attempt ended, and what comes next: the result
 * to keep or cancel, where the examination offers the choice, and the
 * result, where it is released as the attempt is completed, which
 * `actions` opens the review of where the examination allows one; and the
 * `organization` that holds the examination.
 */
export function endPage(
  locale: Locale,
  view: ViewOf<"end">,
  actions: EndActions,
  organization: string | undefined,
): TemplateResult {
  const page = html`${endContent(locale, view, actions)}
    <p class="beside" lang="">${organization}</p>`;
  // The link that leaves Safe Exam Browser, once nothing remains to be
  // saved or chosen (`specs/platform/safe-exam-browser` "Quit link").
  return view.inSafeExamBrowser === true &&
    view.allSaved &&
    view.choice === undefined
    ? html`${page}
        <a class="provatia-button" href="quit.html">
          ${locale.strings.end.quitSafeExamBrowser}
        </a>`
    : page;
}

/** What the player does as an attempt ends or its token is refused. */
interface PlayerActions {
  /**
   * Called as the attempt is completed by `change`, every answer saved or
   * not.
   */
  readonly onCompleted: (change: PositionChange, allSaved: boolean) => void;
  /** Called when the kernel refuses the candidate session token. */
  readonly onRefused: () => void;
}

/**
 * The element of `player`, in `locale`, of the attempt `access` gives, or
 * of its review.
 */
export function playerOf(
  player: PlayerModule,
  locale: PlayerLocale,
  access: AttemptAccess,
  { onCompleted, onRefused }: PlayerActions,
): TemplateResult {
  return html`<provatia-player
    base-url=${access.kernel_url}
    token=${access.candidate_session_token}
    .locale=${locale}
    @provatia-attempt-completed=${(event: Event) => {
      if (event instanceof player.AttemptCompletedEvent) {
        onCompleted(event.change, event.allSaved);
      }
    }}
    @provatia-player-failed=${(event: Event) => {
      if (
        event instanceof player.PlayerFailedEvent &&
        event.error instanceof player.ProblemError &&
        event.error.status === 401
      ) {
        onRefused();
      }
    }}
  ></provatia-player>`;
}

/** The attempt in `player`, whose heading is read and not shown. */
export function attemptPage(
  words: Strings["attempt"],
  player: TemplateResult | typeof nothing,
): TemplateResult {
  return html`<main class="attempt">
    <h1 class="unseen" tabindex="-1">${words.title}</h1>
    ${player}
  </main>`;
}

/** The review of an attempt in `player`, which `onBack` leaves. */
export function reviewPage(
  words: Strings["review"],
  player: TemplateResult | typeof nothing,
  onBack: () => void,
): TemplateResult {
  return html`<main class="attempt">
    <header class="review">
      <h1 tabindex="-1">${words.title}</h1>
      <button class="provatia-button" @click=${onBack}>
        ${words.toResult}
      </button>
    </header>
    ${player}
  </main>`;
}

/**
 * The result page of an examination `organization` holds, whose `actions`
 * open the review of an attempt, where the examination allows one, and the
 * score report of each result that has one.
 */
export function resultPage(
  locale: Locale,
  view: ViewOf<"result">,
  actions: ResultActions,
  organization: string | undefined,
): TemplateResult {
  const words = locale.strings.result;
  const title = view.results[0]?.examination_title;
  return html`<header>
      <h1
        tabindex="-1"
        aria-describedby="result"
        lang=${title === undefined ? nothing : ""}
      >
        ${title ?? words.title}
      </h1>
      <p class="beside">
        <span lang="">${organization}</span><br />
        ${view.name}
      </p>
    </header>
    <div id="result">
      ${resultsOf(view, locale, actions)}
      ${boardRow(view.board, locale.language)}
    </div>`;
}
