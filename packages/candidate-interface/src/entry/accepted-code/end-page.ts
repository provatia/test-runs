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
import { entryOf, type ViewOf } from "../views.ts";
import {
  boardRow,
  quitLink,
  rankOf,
  resultOf,
  reviewButton,
} from "./results.ts";
import {
  closing,
  isReopened,
  mayLeave,
  shownTime,
  whatFollows,
} from "./told.ts";
import { toldMove } from "./turn.ts";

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
 * The choice to keep or cancel a result, with `until` when it may be made:
 * both controls, of which Cancel asks first, in a modal alert dialog that says
 * what a cancel does and to which the focus moves; the dialog closes with
 * either of its controls, or with Escape, and the focus goes back to Cancel.
 */
function choiceOf(
  words: Strings["choice"],
  until: string | undefined,
  onChoose: (chosen: Choice) => void,
): TemplateResult {
  return html`${until === undefined ? nothing : html`<p>${until}</p>`}
    <p>${words.consequence}</p>
    <div class="choices">
      <button
        class="provatia-button"
        data-variant="primary"
        @click=${() => onChoose("kept")}
      >
        ${words.keep}
      </button>
      <button
        class="provatia-button"
        aria-haspopup="dialog"
        @click=${(event: Event) => {
          const dialog = (event.currentTarget as Element).nextElementSibling;
          if (dialog instanceof HTMLDialogElement) {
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
          if (dialog.returnValue !== "") {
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

/**
 * What the end page says, of the answers `lost` among it, without its link out
 * of Safe Exam Browser: in one template, so that its heading keeps the focus as
 * a result comes or goes.
 */
function endContent(
  locale: Locale,
  view: ViewOf<"end">,
  actions: EndActions,
  lost: readonly string[],
): TemplateResult {
  const { language, strings } = locale;
  const { end, allSaved, choice, chosen, movedTo } = view;
  const words = strings.end;
  const heading =
    end === undefined
      ? strings.result.title
      : allSaved
        ? words.allSaved(words[end])
        : words[end];
  const mayChoose =
    choice !== undefined && choice.status !== "awaiting_rescoring";
  // One cancelled before stays so until it is kept, however late.
  const until = isReopened(view.entry)
    ? undefined
    : strings.choice.until(closing(entryOf(view.entry), language));
  const isAwaited = view.result === "awaited";
  const released = view.result === "awaited" ? undefined : view.result;
  // The result of the attempt that ended, after those of earlier ones.
  const last = choice ?? released?.read.results.at(-1);
  const paragraph = (text: string) => html`<p>${text}</p>`;
  return html`<h1 tabindex="-1" aria-describedby="explanation">${heading}</h1>
    <div class="explanation" id="explanation">
      ${allSaved || end === undefined ? nothing : paragraph(words.savedKept)}
      ${lost.map(paragraph)}
      ${end === "terminated" ? paragraph(words.askWhy) : nothing}
      ${
        // The result says so itself.
        end === "cutShort" && last === undefined
          ? paragraph(words.askWhatFollows)
          : nothing
      }
      ${chosen && paragraph(strings.choice[chosen])}
      ${
        choice !== undefined && isReopened(view.entry)
          ? paragraph(strings.choice.reopened)
          : nothing
      }
      ${
        mayChoose && view.unsaved
          ? html`<p class="provatia-notice">${strings.choice[view.unsaved]}</p>`
          : nothing
      }
      ${last && resultOf(last, language, strings.result)}
      ${released && rankOf(released.read, view.entry?.organization_name, locale)}
      ${
        isAwaited
          ? html`<p class="beside late">${strings.reading}</p>`
          : movedTo !== undefined
            ? html`<p>${toldMove(movedTo.title, movedTo.opens_at, locale)}</p>`
            : choice === undefined
              ? whatFollows(view, language).map(paragraph)
              : nothing
      }
    </div>
    ${mayChoose ? choiceOf(strings.choice, until, actions.onChoose) : nothing}
    ${
      released && last
        ? reviewButton(
            released.read,
            strings.result,
            () => actions.onReview(last.attempt),
            true,
          )
        : nothing
    }
    ${released && boardRow(released.board, strings.scoreBoard)}`;
}

/**
 * The page that says how an attempt ended, and what comes next: the result
 * to keep or cancel, where the examination offers the choice, and the
 * result, where it is released as the attempt is completed, which
 * `actions` opens the review of where the examination allows one; and whose
 * attempt it was, at which examination of `organization`, and when it ended.
 * `lost` says of each answer that may not have been saved that it may not.
 */
export function endPage(
  locale: Locale,
  view: ViewOf<"end">,
  actions: EndActions,
  organization: string | undefined,
  lost: readonly string[],
): TemplateResult {
  const { endedAt } = view;
  const entry = entryOf(view.entry);
  const page = html`${endContent(locale, view, actions, lost)}
    <p class="beside">
      ${
        entry === undefined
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
  return mayLeave(view) ? html`${page}${quitLink(locale.strings)}` : page;
}
