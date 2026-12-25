/**
 * The page that says how an attempt ended, with the choice to keep or cancel
 * its result, or the result, where the examination has either.
 */
import type { Choice } from "@provatia/platform-client";
import { DIALOG } from "@provatia/tokens/parts/dialog";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { moveFocus } from "@provatia/tokens/presses";
import { css, html, nothing, type TemplateResult } from "lit";

import type { Locale, Strings } from "../../locales/locale.ts";
import { messagePage, shownTime } from "../pages.ts";
import type { ViewOf } from "../views.ts";
import { boardRow, rankOf, resultOf, reviewButton } from "./results.ts";
import { whatFollows } from "./told.ts";

/** The styles of the choice, whose confirmation floats over the page. */
export const END_STYLES = [
  FLOATING,
  DIALOG,
  css`
    .choices {
      display: flex;
      flex-wrap: wrap;
      gap: var(--provatia-semantic-space-gap-medium);
    }
  `,
];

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
            moveFocus(() => dialog.showModal());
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
            moveFocus(() => dialog?.close(value));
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
  locale: Locale,
  view: ViewOf<"end">,
  actions: EndActions,
): TemplateResult {
  const { language, strings } = locale;
  const { end, allSaved, result, choice, chosen } = view;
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
  const next = whatFollows(view, language);
  if (result === undefined) {
    return messagePage(heading, [...said, ...next]);
  }
  const { onReview } = actions;
  return html`<h1 tabindex="-1" aria-describedby="explanation">${heading}</h1>
    <div class="explanation" id="explanation">
      ${said.map((explanation) => html`<p>${explanation}</p>`)}
      ${
        result === "awaited"
          ? html`<p class="beside late">${strings.reading}</p>`
          : html`${resultOf(result.result, language, strings.result)}
            ${rankOf(result.read, language, strings.result)}
            ${next.map((sentence) => html`<p>${sentence}</p>`)}`
      }
    </div>
    ${
      result === "awaited"
        ? nothing
        : html`${reviewButton(
            result.read,
            strings.result,
            () => onReview(result.result.attempt),
            true,
          )}
          ${boardRow(result.board, language)}`
    }`;
}

/**
 * The page that says how an attempt ended, and what comes next: the result
 * to keep or cancel, where the examination offers the choice, and the
 * result, where it is released as the attempt is completed, which
 * `actions` opens the review of where the examination allows one; and whose
 * attempt it was, at which examination of `organization`, and when it ended.
 */
export function endPage(
  locale: Locale,
  view: ViewOf<"end">,
  actions: EndActions,
  organization: string | undefined,
): TemplateResult {
  const { entry, endedAt } = view;
  const page = html`${endContent(locale, view, actions)}
    <p class="beside">
      ${
        entry === undefined || "ended" in entry
          ? nothing
          : html`<span lang="">${entry.examination_title}</span><br />
              <span lang="">${entry.name}, ${entry.reference}</span><br />`
      }
      <span lang="">${organization}</span>
      ${
        endedAt === undefined
          ? nothing
          : html`<br />${locale.strings.result.completedAt(
                shownTime(endedAt, locale.language),
              )}`
      }
    </p>`;
  // The link that leaves Safe Exam Browser, once nothing remains to be
  // saved or chosen (`specs/platform/safe-exam-browser` "Quit link").
  return entry?.safe_exam_browser === true &&
    view.allSaved &&
    view.choice === undefined
    ? html`${page}
        <a class="provatia-button" href="quit.html">
          ${locale.strings.end.quitSafeExamBrowser}
        </a>`
    : page;
}
