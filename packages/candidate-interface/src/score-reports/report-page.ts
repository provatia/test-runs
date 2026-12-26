/**
 * The score report a candidate keeps (`specs/platform/score-reports`
 * "Report downloaded by its candidate"): a page that prints on one A4 sheet,
 * with the report's values, its number, and its QR code, and the control
 * that downloads its PDF document, which the assessment platform writes in
 * the strings of this page. Loaded as a candidate opens a report, so that
 * no other page loads it.
 */
import type { ReportDocumentRequest } from "@provatia/platform-client";
import { type Bitmap2D, correction, generate } from "lean-qr";
import { toSvgDataURL } from "lean-qr/extras/svg";
import { css, html, nothing, type TemplateResult } from "lit";

import { loading } from "../entry/pages.ts";
import type { ReportView } from "../entry/views.ts";
import type { Language, Locale } from "../locales/locale.ts";
import { REPORT_STRINGS } from "../locales/report.ts";
import { refusalNotice } from "../page/refusal-notice.ts";
import { grouped } from "../page/symbols.ts";
import { valueList } from "../page/value-list.ts";
import { reportValues } from "./report-values.ts";

/**
 * The styles of the report: its QR code beside how it is verified, and, on
 * paper, the report alone on an A4 sheet.
 */
export const STYLES = css`
  .report figure {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--provatia-semantic-space-gap-medium);
    margin: 0;
  }
  .report figure img {
    width: calc(4 * var(--provatia-semantic-size-target));
  }
  .report figcaption {
    display: grid;
    gap: var(--provatia-semantic-space-gap-small);
    flex: 1 1 calc(5 * var(--provatia-semantic-size-target));
  }
  .report .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--provatia-semantic-space-gap-medium);
  }
  @media print {
    .report .actions {
      display: none;
    }
    .report {
      animation: none;
    }
  }
`;

/** The title of the report page, in `language`. */
export function reportTitle(language: Language): string {
  return REPORT_STRINGS[language].title;
}

/**
 * The QR code of `text`, at the error correction level M of the spec,
 * which lean-qr's `generate` takes as both its least and its greatest
 * level (its `GenerateOptions`, in `index.d.ts`).
 */
function qrCodeOf(text: string): Bitmap2D {
  return generate(text, {
    minCorrectionLevel: correction.M,
    maxCorrectionLevel: correction.M,
  });
}

/** Saves `document` as the file `name`, which the browser downloads. */
function save(document: Blob, name: string): void {
  const address = URL.createObjectURL(document);
  const link = window.document.createElement("a");
  link.href = address;
  link.download = name;
  link.click();
  // The browser has taken the file once the click is handled.
  setTimeout(() => URL.revokeObjectURL(address));
}

/** What the controls of the page of a report do. */
interface ReportActions {
  /** Asks for the PDF document, and answers none that is not downloaded. */
  readonly onDownload: (
    printed: ReportDocumentRequest,
  ) => Promise<Blob | undefined>;
  /** Goes back to the result. */
  readonly onBack: () => void;
}

/**
 * The page of the report of `view`, which prints on one sheet, with the
 * controls that download its PDF document, print it, and go back to the
 * result, which `back` names, and with what became of the document.
 */
export function reportPage(
  locale: Locale,
  { report, document }: ReportView,
  back: string,
  { onDownload, onBack }: ReportActions,
): TemplateResult {
  const { language, strings } = locale;
  const words = REPORT_STRINGS[language];
  const { number } = report;
  // The assessment platform prints the document in its own words, in the
  // language of the pages, with its dates in the browser's time zone.
  const download = async () => {
    const { timeZone } = Intl.DateTimeFormat().resolvedOptions();
    const downloaded = await onDownload({ language, time_zone: timeZone });
    if (downloaded !== undefined) {
      save(downloaded, `${words.file(number)}.pdf`);
    }
  };
  return html`<h1 tabindex="-1">${words.title}</h1>
    <p>${`${words.number}: ${grouped(number)}`}</p>
    ${reportValues(language, report)}
    <figure>
      <img
        src=${toSvgDataURL(qrCodeOf(report.qr_code), {
          on: "black",
          off: "white",
        })}
        alt=${words.qrCode}
      />
      <figcaption>
        <p>
          ${report.statement_in_qr_code ? words.verified : words.verifiedOnPage}
        </p>
        ${valueList([
          [words.page, report.page],
          [words.keys, report.keys],
        ])}
      </figcaption>
    </figure>
    ${refusalNotice(document === "failed" ? words.downloadFailed : undefined)}
    ${document === "awaited" ? loading(strings) : nothing}
    <div class="actions">
      <button
        class="provatia-button"
        data-variant="primary"
        @click=${() => {
          void download();
        }}
      >
        ${words.download}
      </button>
      <button class="provatia-button" @click=${() => print()}>
        ${words.print}
      </button>
      <button class="provatia-button" @click=${onBack}>${back}</button>
    </div>`;
}
