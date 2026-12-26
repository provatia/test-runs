/**
 * Files and code of feedback and of a review that do not load until the
 * connection is back, in a file of its own: Vitest gives each file a page, where
 * no other test has loaded that code.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { ItemKey } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { reviewOf } from "../../../samples/attempts.ts";
import { itemMarkup } from "../../../samples/items.ts";
import { RenderingFailedEvent } from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { withoutFile } from "../../blocked-files.ts";
import { placeInPage } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** The address of an image, which each test blocks. */
const IMAGE = "/test/images/canvas.png?awaited";

/** An image, and what a card describes in another. */
const CONTENT = `<p data-catalog-idref="card"><img src="${IMAGE}" alt="Canvas"/></p>`;

/** The card of {@link CONTENT}, of the document `kind`. */
const cardOf = (
  document: { kind: "item" } | { kind: "test_feedback"; index: number },
) => ({
  document,
  catalog: "card",
  card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-file-href mime-type="image/png">${IMAGE}</qti-file-href></qti-card>`,
});

const OF_TEST = `<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="PART" show-hide="show" identifier="done"><qti-content-body>${CONTENT}</qti-content-body></qti-test-feedback>`;

const OF_ITEM = itemMarkup(
  "<p>Mars</p>",
  "",
  `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="right"><qti-content-body>${CONTENT}</qti-content-body></qti-modal-feedback>`,
);

/** player/rendering#Feedback and review asked for again */
test("the images of feedback and of a review, and those of their cards, that did not load are loaded at the host's word", async () => {
  const unblock = await withoutFile("?awaited");
  const ofTest = document.createElement("provatia-test-feedback");
  ofTest.feedback = [OF_TEST];
  ofTest.catalogCards = [cardOf({ kind: "test_feedback", index: 0 })];
  const ofItem = document.createElement("provatia-modal-feedback");
  ofItem.markup = OF_ITEM;
  ofItem.catalogCards = [cardOf({ kind: "item" })];
  const review = document.createElement("provatia-review");
  review.review = {
    ...reviewOf([
      {
        item: "I1" as ItemKey,
        number: 1,
        markup: OF_ITEM,
        stimuli: [],
        catalog_cards: [cardOf({ kind: "item" })],
        portable_custom_interactions: [],
        responses: {},
      },
    ]),
    test_feedback: [OF_TEST],
    catalog_cards: [cardOf({ kind: "test_feedback", index: 0 })],
  };
  const all = [ofTest, ofItem, review];
  for (const shown of all) {
    shown.base = location.origin;
    shown.supports = turnedOn(["linguistic-guidance"]);
    placeInPage(shown);
  }
  /** Whether each image of `shown` has loaded, once it has or has failed. */
  const loaded = (shown: Element) =>
    allThroughShadowRoots(shown.shadowRoot ?? shown, "img").map(
      (image) =>
        (image as HTMLImageElement).complete &&
        (image as HTMLImageElement).naturalWidth > 0,
    );
  const each = () => all.map(loaded);
  await expect.poll(each).toEqual([
    [false, false],
    [false, false],
    [false, false, false, false],
  ]);
  await unblock();
  for (const shown of all) {
    shown.loadAgain();
  }
  await expect.poll(each).toEqual([
    [true, true],
    [true, true],
    [true, true, true, true],
  ]);
});

test("feedback takes the text size that a support asks for once the code that did not load is asked for again", async () => {
  const unblock = await withoutFile("/src/accessibility/pnp-presentation");
  const feedback = document.createElement("provatia-test-feedback");
  feedback.base = location.origin;
  feedback.feedback = [OF_TEST.replace(CONTENT, "<p>Part 1 complete</p>")];
  placeInPage(feedback);
  await feedback.updateComplete;
  const size = () => {
    const [paragraph] = allThroughShadowRoots(
      feedback.shadowRoot ?? feedback,
      "p",
    );
    return paragraph && getComputedStyle(paragraph).fontSize;
  };
  const before = size();
  const failed = nextEvent(feedback, RenderingFailedEvent.type);
  feedback.supports = turnedOn(
    ["text-appearance"],
    "<text-appearance><font-size>24</font-size></text-appearance>",
  );
  await failed;
  expect(size()).toBe(before);
  await unblock();
  feedback.loadAgain();
  await feedback.updateComplete;
  expect(size()).not.toBe(before);
});
