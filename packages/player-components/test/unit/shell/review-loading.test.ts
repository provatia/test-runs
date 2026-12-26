/**
 * The loading of the code of the review, in a file of its own: Vitest gives
 * each file a page, where no other test has loaded that code.
 */
import { expect, test } from "vitest";

import { reviewOf } from "../../../samples/attempts.ts";
import "../../../src/shell/later-components.ts";
import { withoutFile } from "../../blocked-files.ts";
import { placeInPage } from "../../placed-item.ts";

test("a review whose code did not load is shown once its host asks for it again", async () => {
  const unblock = await withoutFile("/src/shell/review-content");
  const review = document.createElement("provatia-review");
  review.review = reviewOf([]);
  placeInPage(review);
  await review.updateComplete;
  const shown = () => review.shadowRoot?.querySelector('[part="review"]');
  expect(shown()).toBeNull();
  await unblock();
  review.loadAgain();
  await expect.poll(shown).not.toBeNull();
});
