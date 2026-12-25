import type { ResponseId } from "@provatia/kernel-client";

export const CHOICE_B = { base: { identifier: "ChoiceB" } };

export const CHOICE_C = { base: { identifier: "ChoiceC" } };

/**
 * The response of an upload interaction, which the stand-in's item
 * declares in the tests that give it one.
 */
export const REPORT = "REPORT" as ResponseId;

/** The first line of a PDF document of version 1.7. */
export const PDF = "%PDF-1.7\n";

/** A PDF document's first line, as an upload interaction reports it. */
export const REPORTED_PDF = {
  base: {
    file: { name: "report.pdf", mime: "application/pdf", data: btoa(PDF) },
  },
};
