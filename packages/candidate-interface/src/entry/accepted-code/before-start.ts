/**
 * The pages of a candidate before the attempt: the waiting page, until they
 * are admitted, and the start page.
 */
import { css, html, nothing, type TemplateResult } from "lit";

import { ATTEMPT_STRINGS } from "../../locales/attempt.ts";
import { BOARD_STRINGS } from "../../locales/board.ts";
import type { Locale } from "../../locales/locale.ts";
import { refusalNotice } from "../../page/refusal-notice.ts";
import { valueList } from "../../page/value-list.ts";
import { boardOf, type ViewOf } from "../views.ts";
import type { PlayerLocale } from "./player-pages.ts";
import { boardAddress, type ResultActions, resultsOf } from "./results.ts";
import { aboutTime, allowed } from "./told.ts";

/** The styles of the link to the score board in what the page says. */
export const BEFORE_START_STYLES = css`
  p a {
    color: inherit;
  }
`;

/**
 * A page of the candidate of `entry`, who waits for an admission or, admitted,
 * to press Start: `heading`, what they wait for, the examination and the
 * candidate's `identity`, what a new attempt allows them, the results of
 * their `earlier` attempts, `action` if given, and `notice` while it holds.
 */
function pageBeforeStart(
  locale: Locale,
  [heading, awaited, identity]: readonly [string, string | undefined, string],
  { entry, earlier }: ViewOf<"waiting" | "start">,
  actions: ResultActions,
  notice: string | undefined,
  action: TemplateResult | typeof nothing = nothing,
): TemplateResult {
  const { language } = locale;
  const board = boardOf(entry);
  return html`<h1 tabindex="-1" aria-describedby="explanation">${heading}</h1>
    ${awaited === undefined ? nothing : html`<p id="explanation">${awaited}</p>`}
    <p class="beside">
      <span lang="">${entry.examination_title}</span><br />
      <span lang="">${entry.organization_name}</span><br />
      ${
        entry.room === undefined
          ? nothing
          : html`${ATTEMPT_STRINGS[language].room}
              <span lang="">${entry.room}</span><br />`
      }
      ${identity}
    </p>
    ${
      entry.attempt_open
        ? nothing
        : html`${valueList(allowed(entry, language))}
            <div
              class="explanation"
              id=${awaited === undefined ? "explanation" : nothing}
            >
              ${aboutTime(entry, language).map(
                (sentence) => html`<p>${sentence}</p>`,
              )}
            </div>`
    }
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
  return pageBeforeStart(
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
  return pageBeforeStart(
    locale,
    [
      start.heading(entry.name),
      undefined,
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
