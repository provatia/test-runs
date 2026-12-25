import type { CandidateReport } from "@provatia/platform-client";
import { correction, generate } from "lean-qr";
import { beforeEach, expect, test } from "vitest";

import { INDONESIAN } from "../src/locales/indonesian.ts";
import { documentRequest, qrCodeOf } from "../src/report-document.ts";

/** The report of the SKD CPNS of `specs/platform/score-reports`. */
const REPORT: CandidateReport = {
  number: "7K3M9QX2T4HW8RNC",
  organization_name: "Bimbel Cerdas",
  examination_title: "Tryout SKD 3",
  name: "Budi Santoso",
  reference: "2027-0042",
  entry_number: 4817,
  completed_at: "2027-03-14T17:30:00Z",
  issued_at: "2027-03-14T17:31:00Z",
  outcomes: [],
  page: "https://ujian.example.org/reports/7K3M9QX2T4HW8RNC",
  qr_code:
    "https://ujian.example.org/reports/7K3M9QX2T4HW8RNC#eyJhbGciOiJFZERTQSJ9.e30.c2lnbmF0dXJl",
  statement_in_qr_code: true,
  keys: "https://ujian.example.org/v1/report-keys/org_1",
};

beforeEach(() => {
  process.env["TZ"] = "Asia/Jakarta";
});

test("a report's PDF document is asked for in the language of the pages and the browser's time zone, and no word of it", () => {
  expect(documentRequest(INDONESIAN)).toEqual({
    language: "id",
    time_zone: "Asia/Jakarta",
  });
});

/** platform/score-reports#Report downloaded */
test("the QR code of a report's page is the code of what the report gives it to hold, at the error correction level M", () => {
  const atM = generate(REPORT.qr_code, {
    minCorrectionLevel: correction.M,
    maxCorrectionLevel: correction.M,
  });
  const atQ = generate(REPORT.qr_code, { minCorrectionLevel: correction.Q });

  expect(qrCodeOf(REPORT.qr_code).toString()).toBe(atM.toString());
  expect(atQ.toString()).not.toBe(atM.toString());
});
