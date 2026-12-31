/**
 * The pages of the candidate interface that its first load shows, the entry
 * page and a message, each a template of native elements that wear the parts
 * of `@provatia/tokens`, with the strings of the candidate's locale. The
 * heading of a page takes the focus as the page arrives, and what it says
 * stands in its description, so that a screen reader reads both. The pages
 * of a candidate whose code is accepted are in `accepted-code/`.
 */
import wordmark from "@provatia/tokens/wordmark.svg";
import { html, nothing, type TemplateResult } from "lit";

import type { FirstStrings, Locale } from "../locales/locale.ts";
import { refusalNotice } from "../page/refusal-notice.ts";
import { CODE_SYMBOLS, grouped, symbolsOf } from "../page/symbols.ts";
import { PRODUCT } from "../page/title.ts";
import type { EntryRefusal, TurnRefusal, ViewOf } from "./views.ts";

/** What the page says of a turn that is still to come. */
export interface ToldTurn {
  /** When it begins, and what the candidate does then. */
  readonly told: string | TemplateResult;
  /** How long it is until then: the line whose id is `ahead`. */
  readonly ahead: HTMLElement;
}

/** Tells of the turn that `refusal` names, in `locale`. */
export type TurnTeller = (
  refusal: TurnRefusal,
  locale: Locale<FirstStrings>,
) => ToldTurn;

/** What the page says of `refusal`, which names no turn. */
function refusalText(
  refusal: Exclude<EntryRefusal, TurnRefusal>,
  { entry }: FirstStrings,
): string {
  return refusal.reason === "incomplete"
    ? entry.incomplete(refusal.missing)
    : entry[refusal.reason];
}

/**
 * Writes what `field` holds in groups, with the caret after the symbol it
 * was after, and returns its symbols.
 */
function regroup(field: HTMLInputElement): string {
  const symbols = symbolsOf(field.value).slice(0, CODE_SYMBOLS);
  const text = grouped(symbols);
  if (text !== field.value) {
    const before = symbolsOf(
      field.value.slice(0, field.selectionEnd ?? field.value.length),
    ).slice(0, CODE_SYMBOLS);
    const caret = grouped(before).length;
    field.value = text;
    field.setSelectionRange(caret, caret);
  }
  return symbols;
}

/** The refusals that typing the code anew answers. */
const OF_THE_CODE: ReadonlySet<EntryRefusal["reason"]> = new Set([
  "incomplete",
  "unknownCode",
]);

/** The refusals after which the same code may be taken later. */
const FOR_THE_MOMENT: ReadonlySet<EntryRefusal["reason"]> = new Set([
  "notOpen",
  "otherVersion",
  "unavailable",
]);

/**
 * The entry page, which takes an access code and shows `openedWith`, that of
 * the page's address, until the candidate changes it: `onEnter` takes a code
 * as soon as it is whole, or when the candidate enters it by the button. The
 * button is shown where the same code may be taken later, and otherwise once
 * the keyboard reaches it. `tellTurn` tells of a turn to come, and is there
 * once a code was refused for one.
 */
export function entryPage(
  locale: Locale<FirstStrings>,
  { refusal, isEntering }: ViewOf<"entry">,
  openedWith: string,
  onEnter: (typed: string) => void,
  tellTurn?: TurnTeller,
): TemplateResult {
  const { entry } = locale.strings;
  const isOfTurn = refusal !== undefined && "opensAt" in refusal;
  const turn = isOfTurn ? tellTurn?.(refusal, locale) : undefined;
  const told =
    refusal === undefined || isOfTurn
      ? turn?.told
      : refusalText(refusal, locale.strings);
  const isOfCode = refusal !== undefined && OF_THE_CODE.has(refusal.reason);
  const mayRetry = refusal !== undefined && FOR_THE_MOMENT.has(refusal.reason);
  return html`<img class="wordmark" src=${wordmark} alt=${PRODUCT} />
    <h1 tabindex="-1">${entry.title}</h1>
    <form
      novalidate
      @submit=${(event: SubmitEvent) => {
        event.preventDefault();
        const form = event.currentTarget as HTMLFormElement;
        onEnter(new FormData(form).get("access_code") as string);
      }}
    >
      <div class="provatia-field">
        <label class="provatia-field-label" for="code">
          ${entry.accessCode}
        </label>
        <input
          class="provatia-field-control code"
          id="code"
          name="access_code"
          .value=${grouped(symbolsOf(openedWith))}
          autocapitalize="characters"
          autocomplete="off"
          autocorrect="off"
          enterkeyhint="go"
          spellcheck="false"
          aria-invalid=${isOfCode ? "true" : nothing}
          aria-describedby=${turn === undefined ? "description" : "description ahead"}
          @input=${(event: Event) => {
            const symbols = regroup(event.currentTarget as HTMLInputElement);
            if (symbols.length === CODE_SYMBOLS) {
              onEnter(symbols);
            }
          }}
        />
        <p
          class=${isOfCode ? "provatia-field-error" : "provatia-field-description"}
          id="description"
          role="status"
        >
          ${isEntering ? entry.entering : isOfCode ? told : entry.description}
        </p>
      </div>
      ${refusalNotice(isEntering || isOfCode ? undefined : told)} ${turn?.ahead}
      <button
        class="provatia-button ${mayRetry ? "" : "unseen"}"
        data-variant="primary"
      >
        ${mayRetry ? entry.retry : entry.enter}
      </button>
    </form>
    ${
      refusal?.reason === "safeExamBrowser"
        ? html`<a
              class="provatia-button"
              data-variant="primary"
              href=${refusal.opening}
            >
              ${entry.openSafeExamBrowser}
            </a>
            <p>${entry.withoutSafeExamBrowser}</p>`
        : nothing
    }`;
}

/**
 * A page that says `explanations` under `title`, with `action` if given.
 */
export function messagePage(
  title: string,
  explanations: readonly string[],
  action?: { readonly label: string; readonly onPress: () => void },
): TemplateResult {
  return html`<h1 tabindex="-1" aria-describedby="explanation">${title}</h1>
    <div class="explanation" id="explanation">
      ${explanations.map((explanation) => html`<p>${explanation}</p>`)}
    </div>
    ${
      action === undefined
        ? nothing
        : html`<button
            class="provatia-button"
            data-variant="primary"
            @click=${() => action.onPress()}
          >
            ${action.label}
          </button>`
    }`;
}
