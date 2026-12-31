/**
 * The results axe-core leaves undecided on the components that their
 * tests accept, each with why the criterion of WCAG 2.2 level AA holds
 * there.
 */
import type { AcceptedIncomplete } from "@provatia/browser-testing/wcag";

/** The undecided results the tests accept. */
export const ACCEPTED_INCOMPLETE: readonly AcceptedIncomplete[] = [
  {
    rule: "bypass",
    holds:
      "A story shows one component in a page of its own, whose blocks repeat on no other page, which success criterion 2.4.1 concerns; a page that embeds the player gives its own means of bypassing its blocks.",
  },
  {
    rule: "color-contrast",
    messageKey: "bgOverlap",
    part: "line-reader-overlay",
    holds:
      "The line reader's bands overlay the text of the line they mark; the tests of @provatia/tokens hold the text beneath them to the contrast of text in each variant.",
  },
  {
    rule: "color-contrast",
    messageKey: "bgOverlap",
    elements: ["input"],
    part: "dashes",
    holds:
      "The dashes of a text entry interaction lie over its field, in text-muted behind the text typed, which they do not cover; the tests of @provatia/tokens hold both colours to the contrast of text on the field.",
  },
  {
    rule: "color-contrast",
    messageKey: "bgOverlap",
    elements: ["p"],
    part: "frame",
    holds:
      "The document of a portable custom interaction is as high as the page and cut off where its content ends, so that nothing of it lies over the message beneath; axe-core takes no account of `overflow: clip`. The tests of @provatia/tokens hold the colour of the message to the contrast of text.",
  },
  {
    rule: "color-contrast",
    messageKey: "elmPartiallyObscured",
    elements: ["td"],
    holds:
      "A table wider than its column goes on past the edge of the region that scrolls it, where axe-core finds the page over it; its cells there have the colours of those in sight, which axe-core measures.",
  },
  {
    rule: "color-contrast",
    messageKey: "emptyValue",
    elements: ["input"],
    part: "dashes",
    holds:
      "An empty field beneath dashes shows no text of its own; the tests of @provatia/tokens hold its dashes to the contrast of text on the field.",
  },
  {
    rule: "color-contrast",
    messageKey: "imgNode",
    elements: ["text"],
    holds:
      "A graphic gap match interaction draws the text of a choice it holds over the image in text-on-action, with a halo of action-default around each glyph, a pair the tests of @provatia/tokens hold to the contrast of text; axe-core takes a drawing for an image, and measures no text of it.",
  },
  {
    rule: "color-contrast",
    messageKey: "shortTextContent",
    elements: ["text"],
    holds:
      "A graphic order interaction draws the place of a hotspot as a numeral in text-on-action on a badge of action-default, a pair the tests of @provatia/tokens hold to the contrast of text; axe-core measures no text of a drawing, and gives the length of the numeral as the reason.",
  },
  {
    rule: "color-contrast",
    messageKey: "shortTextContent",
    elements: ["mi", "mn", "rt"],
    holds:
      "The limit of a sum and the reading above a character are drawn in the colour of the text around them, a pair the tests of @provatia/tokens hold to the contrast of text; in the last or the first line of an item their line, though not their glyph, reaches out of the item, whose background axe-core then does not take for theirs.",
  },
  {
    rule: "color-contrast",
    messageKey: "nonBmp",
    elements: ["mo"],
    holds:
      "A formula draws an operator, such as a sum, in the colour of the text around it, a pair the tests of @provatia/tokens hold to the contrast of text; axe-core leaves out the mathematical operators of Unicode.",
  },
  {
    rule: "video-caption",
    holds:
      'A video shows the caption tracks its content carries, which specs/player/rendering "Media" requires; axe-core cannot tell whether a video without one has sound to caption.',
  },
];
