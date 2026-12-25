/**
 * The score report a candidate keeps (`specs/platform/score-reports`
 * "Report downloaded by its candidate"): a page that prints on one A4 sheet,
 * with the report's values, its number, and its QR code, and the control
 * that downloads its PDF document, which the assessment platform writes in
 * the strings of this page. Loaded as a candidate opens a report, so that
 * no other page loads it.
 */
import {
  type ReportDocumentRequest,
  requestFile,
} from "@provatia/platform-client";
import { type Bitmap2D, correction, generate } from "lean-qr";
import { toSvgDataURL } from "lean-qr/extras/svg";
import { css, html, type TemplateResult } from "lit";

import type { ReportView } from "../entry/views.ts";
import type { Language, Locale } from "../locales/locale.ts";
import { REPORT_STRINGS } from "../locales/report.ts";
import { refusalNotice } from "../page/refusal-notice.ts";
import { grouped } from "../page/symbols.ts";
import { valueList } from "../page/value-list.ts";
import { reportValues, zone } from "./report-values.ts";

/** The modules of white around a QR code, as the staff interface draws them. */
const QUIET_ZONE = 4;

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
export function qrCodeOf(text: string): Bitmap2D {
  return generate(text, {
    minCorrectionLevel: correction.M,
    maxCorrectionLevel: correction.M,
  });
}

/**
 * What the PDF document of a report asks of the platform, which prints it
 * in its own words: the language of these pages, and the browser's time
 * zone, in which its two dates are printed.
 */
export function documentRequest(language: Language): ReportDocumentRequest {
  return { language, time_zone: zone() };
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

/**
 * The page of the report of `view`, which prints on one sheet, with the
 * controls that download its PDF document, print it, and go back to the
 * result, which `back` names and `onBack` shows, and, where the document
 * was not downloaded, that it was not.
 */
export function reportPage(
  locale: Locale,
  { report, download: downloaded, isDownloadFailed }: ReportView,
  back: string,
  onBack: () => void,
): TemplateResult {
  const { language } = locale;
  const words = REPORT_STRINGS[language];
  const download = async () => {
    const printed = documentRequest(language);
    const document = await downloaded((entryToken, signal) =>
      requestFile("POST", `/v1/entry/reports/${report.number}/document`, {
        bearer: entryToken,
        body: printed,
        signal,
      }),
    );
    if (document !== undefined) {
      save(document, `${words.file(report.number)}.pdf`);
    }
  };
  return html`<h1 tabindex="-1">${words.title}</h1>
    <p>${`${words.number}: ${grouped(report.number)}`}</p>
    ${reportValues(language, report)}
    <figure>
      <img
        src=${toSvgDataURL(qrCodeOf(report.qr_code), {
          on: "black",
          off: "white",
          pad: QUIET_ZONE,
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
    ${refusalNotice(isDownloadFailed ? words.downloadFailed : undefined)}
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
