/**
 * The results of a candidate, with what they may open of each, as every page
 * that holds one shows them, and the result page. What staff wrote, such as
 * the examination's title, is in a language nobody stated, which an empty
 * `lang` says.
 */
import type {
  CandidateOutcome,
  CandidateResult,
  CandidateResults,
  MarkerComment,
} from "@provatia/platform-client";
import { css, html, nothing, type TemplateResult } from "lit";

import { ATTEMPT_STRINGS } from "../../locales/attempt.ts";
import { BOARD_STRINGS } from "../../locales/board.ts";
import { COMMENT_STRINGS } from "../../locales/comments.ts";
import type { Language, Locale, Strings } from "../../locales/locale.ts";
import { shownValue } from "../../page/outcome-value.ts";
import { refusalNotice } from "../../page/refusal-notice.ts";
import { VALUE_LIST_STYLES, valueList } from "../../page/value-list.ts";
import { shownTime } from "../pages.ts";
import type { BoardPlace, ViewOf } from "../views.ts";

/** The styles of a result. */
export const RESULT_STYLES = [
  VALUE_LIST_STYLES,
  css`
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
    .total,
    .standing {
      display: grid;
      gap: var(--provatia-semantic-space-gap-small);
    }
    .rank {
      font-size: var(--provatia-semantic-font-size-question);
      font-weight: var(--provatia-semantic-font-weight-strong);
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
  `,
];

/** The address of the score board of `examination`, beside this page. */
export function boardAddress(examination: string): string {
  return new URL(`board.html#${examination}`, document.baseURI).href;
}

/**
 * The entry's number, written without grouping, as the board writes it, and
 * a link to the score board it stands on.
 */
export function boardRow(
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

/**
 * The control that opens the review of an attempt, where the examination
 * allows one: the job of the page where `isJob` holds and it shows solutions.
 */
export function reviewButton(
  {
    reviewable: isReviewable,
    solutions_readable: hasSolutions,
  }: CandidateResults,
  strings: Strings["result"],
  onPress: () => void,
  isJob: boolean,
): TemplateResult | typeof nothing {
  return isReviewable
    ? html`<button
        class="provatia-button"
        data-variant=${isJob && hasSolutions ? "primary" : nothing}
        @click=${onPress}
      >
        ${hasSolutions ? strings.reviewWithSolutions : strings.review}
      </button>`
    : nothing;
}

/** How many attempts more the candidate may make, where they may. */
function attemptsLeft(
  { attempts_left: left }: CandidateResults,
  language: Language,
): TemplateResult | typeof nothing {
  return left === 0
    ? nothing
    : html`<p class="beside">
        ${ATTEMPT_STRINGS[language].mayTakeAgain(left)}
      </p>`;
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
export function resultOf(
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
 * The candidate's rank among those ranked, by which attempt of each, with
 * until when it may change, or whether they are within its cut; or that it is
 * still to come.
 */
export function rankOf(
  {
    rank,
    ranked_attempt: by,
    rank_given_at: givenAt,
    cut_label: cutLabel,
  }: CandidateResults,
  language: Language,
  strings: Strings["result"],
): TemplateResult | typeof nothing {
  if (rank === undefined) {
    return givenAt === undefined
      ? nothing
      : html`<p class="beside">${strings.rankToCome}</p>`;
  }
  const number = new Intl.NumberFormat(language);
  const words = givenAt === undefined ? strings.rank : strings.rankSoFar;
  const beside = [
    ...(by === undefined ? [] : [ATTEMPT_STRINGS[language].rankedBy[by]]),
    ...(givenAt === undefined
      ? []
      : [strings.rankOpenUntil(shownTime(givenAt, language))]),
  ];
  return html`<div class="standing">
    <p class="rank">
      ${words(number.format(rank.rank), number.format(rank.ranked))}
    </p>
    ${
      beside.length === 0
        ? nothing
        : html`<p class="beside">${beside.join(" ")}</p>`
    }
    ${
      rank.cut === undefined || cutLabel === undefined
        ? nothing
        : html`<p>
              ${rank.cut.within ? strings.withinCut : strings.outsideCut}:
              <span lang="">${cutLabel}</span>
            </p>
            <p class="beside">${strings.cutRule}</p>`
    }
  </div>`;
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
      @click=${() => onReport(number)}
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
export function resultsOf(
  view: ViewOf<"result">,
  { language, strings }: Locale,
  { onReview, onReport }: ResultActions,
  isBefore = false,
): TemplateResult {
  const { read, unopened, isSuspended } = view;
  const { results } = read;
  const words = strings.result;
  // The rank is that of one attempt, and one still to come is said last.
  const ranked = read.rank?.attempt ?? results.at(-1)?.attempt;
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
      ${attempt === ranked ? rankOf(read, language, words) : nothing}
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
      ${reviewButton(
        read,
        words,
        () => onReview(attempt),
        !isBefore && results.length === 1,
      )}
      ${reportOf(result, words, onReport)}
    </section>`;
  })}`;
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
  const title = view.read.results[0]?.examination_title;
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
      ${attemptsLeft(view.read, locale.language)}
      ${boardRow(view.board, locale.language)}
    </div>`;
}
