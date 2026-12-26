/**
 * The results axe-core leaves undecided on the screens, and on their controls
 * in the gallery, that both their tests accept, each with why the criterion
 * of WCAG 2.2 level AA holds there.
 */
import type { AcceptedIncomplete } from "@provatia/browser-testing/wcag";

/** The undecided results the tests accept. */
export const ACCEPTED_INCOMPLETE: readonly AcceptedIncomplete[] = [
  {
    rule: "color-contrast",
    messageKey: "shortTextContent",
    elements: ["text"],
    holds:
      "The number of a place on a picture is a numeral in text-default on a badge of surface-default, or the reverse, a pair the tests of @provatia/tokens hold to the contrast of text; axe-core measures no text of a drawing, and gives the length of the numeral as the reason.",
  },
];
