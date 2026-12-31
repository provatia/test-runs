/**
 * The lookup page of score reports (`specs/platform/score-reports` "Looking
 * up a report"), at `/reports/` and a report's number, which anyone opens
 * from a report's QR code or types a number into. It sends the number alone:
 * what the address holds after `#` stays in the browser, which verifies it
 * where no report has the number any more.
 */
import "@provatia/tokens/tokens.css";
import "../page/page.css";

import { REQUEST_TIMEOUT_MILLISECONDS } from "@provatia/kernel-client";
import { type LookedUpReport, request } from "@provatia/platform-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { PAGE } from "@provatia/tokens/parts/page";
import { SELECT } from "@provatia/tokens/parts/select";
import { css, html, LitElement, nothing, type TemplateResult } from "lit";

import type { Language } from "../locales/locale.ts";
import { REPORT_STRINGS } from "../locales/report.ts";
import { COLUMN } from "../page/column.ts";
import { LANGUAGE_STYLES } from "../page/language.ts";
import { PageLanguage } from "../page/page-language.ts";
import { refusalNotice } from "../page/refusal-notice.ts";
import { grouped, symbolsOf } from "../page/symbols.ts";
import { UNSEEN } from "../page/unseen.ts";
import { VALUE_LIST_STYLES } from "../page/value-list.ts";
import type { NotFound } from "./not-found.ts";
import { reportValues, zonedTime } from "./report-values.ts";

/** The path under which each report has its page. */
const REPORTS = "/reports/";

/**
 * What the page shows of the number looked up; `empty` where Check was
 * pressed with no number typed.
 */
type Shown =
  | {
      readonly kind: "none" | "empty" | "checking" | "unavailable";
    }
  | { readonly kind: "found"; readonly report: LookedUpReport }
  | NotFound;

/**
 * What the address of the page holds after `/reports/`, as it stands where it
 * cannot be decoded; empty for another path.
 */
function addressed(): string {
  const [, typed = ""] = location.pathname.split(REPORTS);
  try {
    return decodeURIComponent(typed);
  } catch {
    return typed;
  }
}

/**
 * Whether `report` is issued, or since when it is withdrawn and whether a
 * newer one took its place.
 */
function stateOf(report: LookedUpReport, language: Language): string {
  const words = REPORT_STRINGS[language].lookUp;
  if (report.state === "issued") {
    return words.isIssued;
  }
  const withdrawn = words.withdrawn(zonedTime(report.withdrawn_at, language));
  return report.replaced ? `${withdrawn} ${words.isReplaced}` : withdrawn;
}

class ProvatiaReportLookup extends LitElement {
  static override properties = {
    shown: { state: true },
  };

  static override styles = [
    PAGE,
    FOCUS,
    BUTTON,
    FIELD,
    NOTICE,
    SELECT,
    COLUMN,
    UNSEEN,
    LANGUAGE_STYLES,
    VALUE_LIST_STYLES,
    css`
      :host {
        display: block;
      }
      main,
      form,
      #report {
        display: grid;
        justify-items: start;
        gap: var(--provatia-semantic-space-gap-large);
      }
      main {
        padding-block: var(--provatia-semantic-space-gap-section);
      }
      form,
      #report,
      .provatia-field {
        width: 100%;
      }
      #report {
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .number {
        font-weight: var(--provatia-semantic-font-weight-strong);
        text-transform: uppercase;
      }
    `,
  ];

  declare shown: Shown;

  /** The number the page was opened with. */
  readonly #openedWith = addressed();

  readonly #language = new PageLanguage(
    (language) => REPORT_STRINGS[language].lookUp.title,
    () => this.requestUpdate(),
  );

  /** Aborts the lookup under way. */
  #lookup = new AbortController();

  constructor() {
    super();
    this.shown = { kind: "none" };
  }

  override connectedCallback(): void {
    super.connectedCallback();
    if (symbolsOf(this.#openedWith) !== "") {
      void this.#lookUp(this.#openedWith);
    }
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#lookup.abort();
  }

  override render(): TemplateResult {
    const { shown } = this;
    const language = this.#language.shown;
    const words = REPORT_STRINGS[language];
    const isRefused = shown.kind === "empty" || shown.kind === "unknown";
    return html`${this.#language.choice()}
      <main>
        <h1>${words.lookUp.title}</h1>
        <form
          novalidate
          @submit=${(event: SubmitEvent) => {
            event.preventDefault();
            const form = event.currentTarget as HTMLFormElement;
            void this.#lookUp(new FormData(form).get("number") as string);
          }}
        >
          <div class="provatia-field">
            <label class="provatia-field-label" for="number">
              ${words.number}
            </label>
            <input
              class="provatia-field-control number"
              id="number"
              name="number"
              .value=${grouped(symbolsOf(this.#openedWith))}
              autocapitalize="characters"
              autocomplete="off"
              autocorrect="off"
              enterkeyhint="search"
              spellcheck="false"
              aria-invalid=${isRefused ? "true" : nothing}
              aria-describedby="description"
            />
            <p
              class=${isRefused ? "provatia-field-error" : "provatia-field-description"}
              id="description"
              role="status"
            >
              ${
                shown.kind === "checking"
                  ? words.lookUp.checking
                  : shown.kind === "empty"
                    ? words.lookUp.empty
                    : shown.kind === "unknown"
                      ? shown.said(language)
                      : words.lookUp.description
              }
            </p>
          </div>
          ${refusalNotice(
            shown.kind === "unavailable" ? words.lookUp.unavailable : undefined,
          )}
          <button class="provatia-button" data-variant="primary">
            ${words.lookUp.check}
          </button>
        </form>
        <div id="report">
          <p role="status">
            ${
              shown.kind === "found"
                ? stateOf(shown.report, language)
                : shown.kind === "stated"
                  ? shown.said(language)
                  : ""
            }
          </p>
          ${"report" in shown ? this.#report(shown.report, language) : nothing}
        </div>
      </main>`;
  }

  async #lookUp(typed: string): Promise<void> {
    this.#lookup.abort();
    const lookup = new AbortController();
    this.#lookup = lookup;
    const number = symbolsOf(typed);
    if (number === "") {
      this.shown = { kind: "empty" };
      return;
    }
    this.shown = { kind: "checking" };
    const get = <Read>(resource: string, name: string) =>
      request<Read>("GET", `/v1/${resource}/${encodeURIComponent(name)}`, {
        signal: lookup.signal,
        timeoutMilliseconds: REQUEST_TIMEOUT_MILLISECONDS,
      });
    const read = await get<LookedUpReport>("reports", number);
    const shown: Shown | undefined = read.ok
      ? { kind: "found", report: read.value }
      : read.status === 404 || read.status === 400
        ? await import("./not-found.ts").then(
            ({ notFound }) =>
              notFound(number, location.hash, (organization) =>
                get("report-keys", organization),
              ),
            () => undefined,
          )
        : undefined;
    if (!lookup.signal.aborted) {
      this.shown = shown ?? { kind: "unavailable" };
    }
  }

  /**
   * What an issued report shows, and, where it was signed again, that a QR code
   * printed before then no longer verifies without a connection.
   */
  #report(
    report: LookedUpReport,
    language: Language,
  ): TemplateResult | typeof nothing {
    if (report.state !== "issued") {
      return nothing;
    }
    const words = REPORT_STRINGS[language];
    const { signed_again_at: signedAgain } = report;
    return html`${
      signedAgain === undefined
        ? nothing
        : html`<p class="provatia-notice">
            ${words.lookUp.signedAgain(zonedTime(signedAgain, language))}
          </p>`
    }
    ${reportValues(language, report)}`;
  }
}

customElements.define("provatia-report-lookup", ProvatiaReportLookup);
