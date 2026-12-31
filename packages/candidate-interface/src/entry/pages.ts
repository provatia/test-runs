/**
 * The pages of the candidate interface that its first load shows, the entry
 * page and a message, each a template of native elements that wear the parts
 * of `@provatia/tokens`, with the strings of the candidate's locale. The
 * heading of a page takes the focus as the page arrives, and what it says
 * stands in its description, so that a screen reader reads both. The pages
 * of a candidate whose code is accepted are in `accepted-code/`.
 */
import { whenShownAfter } from "@provatia/platform-client";
import wordmark from "@provatia/tokens/wordmark.svg";
import { html, nothing, type TemplateResult } from "lit";

import type { FirstStrings, Language, Locale } from "../locales/locale.ts";
import { refusalNotice } from "../page/refusal-notice.ts";
import { CODE_SYMBOLS, grouped, symbolsOf } from "../page/symbols.ts";
import { PRODUCT } from "../page/title.ts";
import type { EntryRefusal, ViewOf } from "./views.ts";

const MINUTE_MILLISECONDS = 60_000;

/** `instant` in the time zone of the browser, as `language` writes it. */
export function shownTime(
  instant: string,
  language: Language,
  hasDate = true,
): string {
  return new Date(instant).toLocaleString(language, {
    dateStyle: hasDate ? "medium" : undefined,
    timeStyle: "short",
    hourCycle: "h23",
  });
}

/** `instant` as {@link shownTime} writes it, and today without its date. */
export function shownSoon(instant: string, language: Language): string {
  const isToday =
    new Date(instant).toDateString() === new Date().toDateString();
  return shownTime(instant, language, !isToday);
}

/** The units that a wait is told in, in minutes, the longest first. */
const UNITS = [
  ["day", 1440],
  ["hour", 60],
  ["minute", 1],
] as const;

/**
 * How long `minutes` are, in the longest unit they hold and the next, such as
 * "in 1 hour 35 minutes", or "now".
 */
export function shownWait(minutes: number, language: Language): string {
  for (const [index, [unit, length]] of UNITS.entries()) {
    if (minutes >= length) {
      const wait = new Intl.RelativeTimeFormat(language).format(
        Math.floor(minutes / length),
        unit,
      );
      const [next, nextLength = 1] = UNITS[index + 1] ?? [];
      const rest = Math.floor((minutes % length) / nextLength);
      return next === undefined || rest === 0
        ? wait
        : `${wait} ${rest.toLocaleString(language, { style: "unit", unit: next, unitDisplay: "long" })}`;
    }
  }
  return new Intl.RelativeTimeFormat(language, { numeric: "auto" }).format(
    0,
    "second",
  );
}

/**
 * A line that says how long it is until the turn that begins at `instant`,
 * which holds on a computer whose time zone is not that of the room. It is
 * written anew each minute while it is in the page, and stands in no status,
 * which would have a screen reader say it each time.
 */
function turnAhead(
  instant: string,
  { language, strings: { entry } }: Locale<FirstStrings>,
): HTMLElement {
  const line = document.createElement("p");
  line.id = "ahead";
  const write = () => {
    const left = Math.max(0, Date.parse(instant) - Date.now());
    line.textContent = entry.begins(
      shownWait(Math.ceil(left / MINUTE_MILLISECONDS), language),
    );
    if (left > 0) {
      whenShownAfter(left % MINUTE_MILLISECONDS || MINUTE_MILLISECONDS, () => {
        if (line.isConnected) {
          write();
        }
      });
    }
  };
  write();
  return line;
}

/** What the page says of `refusal`, in the strings of `locale`. */
function refusalText(
  refusal: EntryRefusal,
  { language, strings: { entry } }: Locale<FirstStrings>,
): string | TemplateResult {
  switch (refusal.reason) {
    case "incomplete":
      return entry.incomplete(refusal.missing);
    case "notOpen":
      return entry.notOpen(shownSoon(refusal.opensAt, language), refusal.room);
    case "moved":
      return html`${entry.moved(shownSoon(refusal.opensAt, language))}
        <span lang="">${refusal.title}</span>`;
    case "safeExamBrowser":
      return entry.safeExamBrowser;
    default:
      return entry[refusal.reason];
  }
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
 * the keyboard reaches it.
 */
export function entryPage(
  locale: Locale<FirstStrings>,
  { refusal, isEntering }: ViewOf<"entry">,
  openedWith: string,
  onEnter: (typed: string) => void,
): TemplateResult {
  const { entry } = locale.strings;
  const told = refusal === undefined ? undefined : refusalText(refusal, locale);
  const isOfCode = refusal !== undefined && OF_THE_CODE.has(refusal.reason);
  const mayRetry = refusal !== undefined && FOR_THE_MOMENT.has(refusal.reason);
  const ahead =
    !isEntering && refusal !== undefined && "opensAt" in refusal
      ? turnAhead(refusal.opensAt, locale)
      : undefined;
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
          aria-describedby=${ahead === undefined ? "description" : "description ahead"}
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
      ${refusalNotice(isEntering || isOfCode ? undefined : told)} ${ahead}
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

/** Says that an answer is awaited, once it has been for a second. */
export function loading({ reading }: FirstStrings): TemplateResult {
  return html`<p class="beside late" role="status">${reading}</p>`;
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
