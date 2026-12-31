/**
 * What is said over the page of a tab that holds an entry, to whoever opens
 * another access code in it: a browser may hand the slip of the next candidate
 * to the tab of the one before, as Safari on an iPhone does.
 */
import { moveFocus } from "@provatia/tokens/presses";
import { html, type TemplateResult } from "lit";

import type { Strings } from "../../locales/locale.ts";

/**
 * A modal alert dialog that says that `name` is using the page, and how to
 * leave it for the other code; `onClose` is called once the candidate goes on
 * as `name`. Whoever places it shows it.
 */
export function otherCodeDialog(
  words: Strings["otherCode"],
  name: string,
  onClose: () => void,
): TemplateResult {
  return html`<dialog
    class="provatia-floating provatia-dialog"
    id="other-code"
    role="alertdialog"
    aria-labelledby="other-code-title"
    aria-describedby="other-code-explanation"
    @close=${({ currentTarget }: Event) => {
      // Told late, once a code opened since may have shown it again.
      if (!(currentTarget as HTMLDialogElement).open) {
        onClose();
      }
    }}
  >
    <form
      method="dialog"
      @submit=${(event: SubmitEvent) => {
        event.preventDefault();
        const dialog = (event.currentTarget as Element).closest("dialog");
        moveFocus(() => dialog?.close());
      }}
    >
      <h2 id="other-code-title" class="provatia-dialog-title">
        ${words.title(name)}
      </h2>
      <p id="other-code-explanation">${words.explanation}</p>
      <div class="provatia-dialog-actions">
        <button class="provatia-button" data-variant="primary">
          ${words.goOn(name)}
        </button>
      </div>
    </form>
  </dialog>`;
}
