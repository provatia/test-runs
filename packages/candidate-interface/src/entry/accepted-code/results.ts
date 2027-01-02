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
  MarkerComments,
} from "@provatia/platform-client";
import { css, html, nothing, type TemplateResult } from "lit";

import { COMMENT_STRINGS } from "../../locales/comments.ts";
import type { Language, Locale, Strings } from "../../locales/locale.ts";
import {
  isNull,
  measureAmong,
  outcomeLabel,
  shownValue,
} from "../../page/outcome-value.ts";
import { loading } from "../../page/loading.ts";
import { refusalNotice } from "../../page/refusal-notice.ts";
import { isInSafeExamBrowser } from "../../page/safe-exam-browser.ts";
import { grouped } from "../../page/symbols.ts";
import { VALUE_LIST_STYLES, valueList } from "../../page/value-list.ts";
import type { BoardPlace, ViewOf } from "../views.ts";
import { isAhead, shownTime } from "./told.ts";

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
    .comments {
      display: grid;
      width: 100%;
      gap: var(--provatia-semantic-space-gap-small);
    }
    .comments [lang] {
      overflow-wrap: anywhere;
      white-space: pre-wrap;
    }
    .comments [lang] + [lang] {
      padding-block-start: var(--provatia-semantic-space-gap-small);
      border-block-start: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-subtle);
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
  words: Strings["scoreBoard"],
): TemplateResult | typeof nothing {
  return board === undefined
    ? nothing
    : html`<p class="beside">${words.yourNumber(String(board.number))}</p>
        <a class="provatia-button" href=${boardAddress(board.examination)}>
          ${words.toBoard}
        </a>`;
}

/**
 * What a result awaits that is not final, by its `status`: in the place of a
 * value that rests on it, and said of the result.
 */
function awaitedBy(
  status: CandidateResult["status"],
  strings: Strings["result"],
): { readonly value: string; readonly notice: string } {
  switch (status) {
    case "awaiting_marking":
      return { value: strings.awaitsMark, notice: strings.awaitingMarks };
    case "awaiting_outcome":
      return { value: strings.stillToCome, notice: strings.awaitingScore };
    default:
      return { value: strings.beingComputed, notice: strings.computedAgain };
  }
}

/**
 * An outcome of a result: its value, with the range declared for it, or what
 * the result awaits.
 */
function outcomeValue(
  outcome: CandidateOutcome,
  status: CandidateResult["status"],
  language: Language,
  strings: Strings["result"],
): TemplateResult {
  const { value } = outcome;
  if (value === undefined) {
    return html`<span class="of">${awaitedBy(status, strings).value}</span>`;
  }
  if (isNull(value)) {
    return html`<span class="of">${strings.noScore}</span>`;
  }
  const shown = shownValue(value, language);
  const measure = measureAmong(outcome, language);
  // The space is of the value's own text: Chromium leaves one that stands
  // alone out of the description of the page's heading.
  return measure === ""
    ? html`${shown}`
    : html`${`${shown} `}<span class="of">${measure}</span>`;
}

/** The outcomes of a result, the first as its score and the others below. */
function outcomesOf(
  { outcomes, status }: CandidateResult,
  language: Language,
  strings: Strings["result"],
): TemplateResult {
  const [first, ...others] = outcomes;
  return html`${
    first === undefined
      ? nothing
      : html`<div class="total">
          <p class="label">${outcomeLabel(first, strings)}</p>
          <p
            class=${
              first.value === undefined || isNull(first.value)
                ? nothing
                : "score"
            }
          >
            ${outcomeValue(first, status, language, strings)}
          </p>
        </div>`
  }
  ${
    others.length === 0
      ? nothing
      : valueList(
          others.map((outcome) => [
            outcomeLabel(outcome, strings),
            outcomeValue(outcome, status, language, strings),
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
export function attemptsLeft(
  { attempts_left: left }: CandidateResults,
  strings: Strings["result"],
): TemplateResult | typeof nothing {
  return left === 0
    ? nothing
    : html`<p class="beside">${strings.attemptsLeft(left)}</p>`;
}

/**
 * What the markers of a response wrote, each as plain text with its line
 * breaks, and that its score was corrected since, where it was.
 */
function commentsOf(
  { number, comments, score_corrected: isCorrected }: MarkerComments,
  language: Language,
): TemplateResult {
  const words = COMMENT_STRINGS[language];
  return html`<div class="comments">
    <p class="label">
      ${words.commentsOn(comments.length, number?.toString())}
    </p>
    ${comments.map((comment) => html`<p lang="" dir="auto">${comment}</p>`)}
    ${
      isCorrected
        ? html`<p class="beside">${words.correctedSince(comments.length)}</p>`
        : nothing
    }
  </div>`;
}

/**
 * A result: its outcomes, when they were corrected after the release, what it
 * awaits until it is final, and that a failure ended a part of it early.
 */
export function resultOf(
  result: CandidateResult,
  language: Language,
  strings: Strings["result"],
): TemplateResult {
  return html`${outcomesOf(result, language, strings)}
  ${
    result.corrected_at === undefined
      ? nothing
      : html`<p class="provatia-notice">
          ${strings.corrected(shownTime(result.corrected_at, language))}
        </p>`
  }
  ${
    result.status === "final"
      ? nothing
      : html`<p class="provatia-notice">
          ${awaitedBy(result.status, strings).notice}
        </p>`
  }
  ${
    result.outcomes.some(({ value }) => isNull(value))
      ? html`<p class="provatia-notice">${strings.withoutScore}</p>`
      : nothing
  }
  ${
    result.cut_short
      ? html`<p class="provatia-notice">${strings.cutShort}</p>`
      : nothing
  }
  ${(result.marker_comments ?? []).map((written) => commentsOf(written, language))}`;
}

/**
 * The candidate's rank among those ranked, by which attempt of each: the one
 * so far, with until when, or for how many results, it may change, or the
 * final one, with when that changed, and whether they are within the cut that
 * `organization` applies; or that it is still to come.
 */
export function rankOf(
  {
    rank,
    rank_to_come: isToCome,
    ranked_attempt: by,
    closes_at: closesAt,
    cut_label: cutLabel,
  }: CandidateResults,
  organization: string | undefined,
  { language, strings: { result: strings } }: Locale,
): TemplateResult | typeof nothing {
  if (rank === undefined) {
    return isToCome
      ? html`<p class="beside">${strings.rankToCome}</p>`
      : nothing;
  }
  const number = new Intl.NumberFormat(language);
  const words = rank.final ? strings.rank : strings.rankSoFar;
  const { changed_at: changedAt, cut, to_rank: awaited } = rank;
  const changed = cut === undefined ? "rankChanged" : "standingChanged";
  const beside = [
    ...(by === undefined ? [] : [strings.rankedBy[by]]),
    ...(closesAt !== undefined
      ? [
          strings.rankOpenUntil(
            isAhead(closesAt) ? shownTime(closesAt, language) : undefined,
          ),
        ]
      : rank.final
        ? []
        : [strings.rankAwaits(awaited, number.format(awaited))]),
    ...(changedAt === undefined
      ? []
      : [strings[changed](shownTime(changedAt, language))]),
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
      cut === undefined || cutLabel === undefined
        ? nothing
        : html`<p>
              ${cut.within ? strings.withinCut : strings.outsideCut}:
              <span lang="">${cutLabel}</span>
            </p>
            ${
              organization === undefined
                ? nothing
                : html`<p class="beside">${strings.cutRule(organization)}</p>`
            }
            ${
              cut.eligible
                ? nothing
                : html`<p class="beside">${strings.cutUnmet}</p>`
            }`
    }
  </div>`;
}

/** Where the download of a score report stands that is not there. */
export type Download =
  "awaited" | "failed" | "suspended" | "unprintable" | "withdrawn";

/** What the controls beside a result do as the candidate presses them. */
export interface ResultActions {
  /** Opens the review of an attempt. */
  readonly onReview: (attempt: string) => void;
  /** Downloads the score report of a number. */
  readonly onReport: (number: string) => void;
  /** Where each of those downloads stands that is not there, by its number. */
  readonly downloads: ReadonlyMap<string, Download>;
}

/** The link that leaves Safe Exam Browser. */
export function quitLink({ end }: Strings): TemplateResult {
  return html`<a class="provatia-button" href="quit.html">
    ${end.quitSafeExamBrowser}
  </a>`;
}

/**
 * The download of the score report of a result, with the report it took the
 * place of, or why there is none, where the examination issues reports
 * (`specs/platform/score-reports` "Report downloaded by its candidate").
 */
function reportOf(
  {
    report_number: number,
    report_replaces: replaced,
    report_absence: absence,
  }: CandidateResult,
  { language, strings }: Locale,
  { onReport, downloads }: ResultActions,
): TemplateResult | typeof nothing {
  const words = strings.result;
  if (number === undefined) {
    return absence === undefined
      ? nothing
      : html`<p class="beside">
          ${
            {
              pending: words.reportPending,
              terminated: words.noReport,
              no_score: words.noReportWithoutScore,
            }[absence]
          }
        </p>`;
  }
  if (isInSafeExamBrowser()) {
    return html`<p class="beside">${words.reportElsewhere}</p>`;
  }
  const download = downloads.get(number);
  const why = {
    awaited: undefined,
    failed: words.reportFailed,
    suspended: strings.serviceSuspended.explanation,
    unprintable: words.reportUnprintable,
    withdrawn: words.reportWithdrawn,
  };
  return html`${refusalNotice(download && why[download])}
    ${download === "awaited" ? loading(strings) : nothing}
    ${
      replaced === undefined
        ? nothing
        : html`<p class="beside">
            ${words.reportReplaces(
              grouped(replaced.number),
              shownTime(replaced.withdrawn_at, language),
            )}
          </p>`
    }
    <button class="provatia-button" @click=${() => onReport(number)}>
      ${words.report}
    </button>`;
}

/**
 * The results of `view`, each with the control that opens its review, where
 * the examination allows one, and its score report where it has one; each
 * headed by its time where there are several, and on a page before another
 * attempt, which `isBefore` says.
 */
export function resultsOf(
  view: ViewOf<"result">,
  locale: Locale,
  actions: ResultActions,
  organization: string | undefined,
  isBefore = false,
): TemplateResult {
  const { language, strings } = locale;
  const { read, unopened, isSuspended } = view;
  const { results } = read;
  const words = strings.result;
  const isAlone = !isBefore && results.length === 1;
  // The rank is that of one attempt, and one still to come is said last.
  const ranked = read.rank?.attempt ?? results.at(-1)?.attempt;
  return html`${results.map((result) => {
    const { attempt } = result;
    const completed = shownTime(result.completed_at, language);
    return html`<section
      aria-labelledby=${isAlone ? nothing : `result-${attempt}`}
    >
      ${
        isAlone
          ? nothing
          : html`<h2 id="result-${attempt}">${words.heading(completed)}</h2>`
      }
      ${
        // Before the scores, which nobody is to read without it.
        result.terminated
          ? html`<p class="provatia-notice">${strings.end.terminated}</p>`
          : nothing
      }
      ${resultOf(result, language, words)}
      ${attempt === ranked ? rankOf(read, organization, locale) : nothing}
      ${
        isAlone
          ? html`<p class="beside">${words.completedAt(completed)}</p>`
          : nothing
      }
      ${refusalNotice(
        unopened === attempt
          ? isSuspended === true
            ? strings.serviceSuspended.explanation
            : words.unavailable
          : undefined,
      )}
      ${reviewButton(read, words, () => actions.onReview(attempt), isAlone)}
      ${reportOf(result, locale, actions)}
    </section>`;
  })}`;
}

/**
 * The result page of `entry`, whose `actions` open the review of an attempt,
 * where the examination allows one, and download the score report of each
 * result that has one; in the Safe Exam Browser that the examination requires,
 * with the link that leaves it, since nothing is left to be saved. A school's
 * own opens the link's address as a page like any other.
 */
export function resultPage(
  locale: Locale,
  view: ViewOf<"result">,
  actions: ResultActions,
  entry: ViewOf<"end">["entry"],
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
        <span lang="">${entry?.organization_name}</span><br />
        <span lang="">${view.name}</span>
      </p>
    </header>
    <div id="result">
      ${resultsOf(view, locale, actions, entry?.organization_name)}
      ${attemptsLeft(view.read, words)}
      ${boardRow(view.board, locale.strings.scoreBoard)}
      ${
        entry?.safe_exam_browser === true && isInSafeExamBrowser()
          ? quitLink(locale.strings)
          : nothing
      }
    </div>`;
}
