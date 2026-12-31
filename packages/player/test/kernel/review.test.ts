import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { nextEvent } from "@provatia/browser-testing/events";
import type { SaveId } from "@provatia/kernel-client";
import {
  annulItem,
  attemptResult,
  type Opening,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { OPERATIONS } from "@provatia/kernel-testing/test-packages";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import {
  loadLaterComponents,
  type ProvatiaItem,
} from "@provatia/player-components";
import { ENGLISH, ENGLISH_LATER } from "@provatia/player-components/locales";
import { expect, test, vi } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { AttemptCompletedEvent, type ProvatiaPlayer } from "../../src/index.ts";
import {
  candidateClient,
  endTest,
  interceptRequests,
  moveTo,
  noticesOf,
  openPlayer,
  placePlayer,
  recordRequests,
  textOf,
} from "./placed-player.ts";

/** The test feedback the operations package shows at its end. */
const FINISHED = "You have finished the Mars report.";

/**
 * The seconds until the end of the delivery in which a candidate types a
 * comment to it, as `typing.test.ts` gives an answer.
 */
const ENDING_SECONDS = 15;

/** The feedback of the operations package's I2 for a wrong choice. */
const WRONG = "Think of the colour of rust.";

/**
 * Answers the operations package's I2 with `choice` in a player of an
 * attempt that `opening` sets apart, ends the attempt, and returns the
 * player's review once the kernel's review shows.
 */
async function reviewOf(
  opening: Opening,
  choice: string,
): Promise<HTMLElement> {
  const element = await openPlayer(OPERATIONS, opening);
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await userEvent.click(
    await whenShown(element, `[data-choice-identifier="${choice}"]`),
  );
  await endTest(element);
  const review = await whenShown(element, "provatia-review");
  await expect
    .poll(() => review.shadowRoot?.querySelector('[part="review"]'))
    .not.toBeNull();
  return review;
}

/** The items the review `review` shows. */
function reviewedItems(review: HTMLElement): ProvatiaItem[] {
  return [...(review.shadowRoot?.querySelectorAll("provatia-item") ?? [])];
}

/**
 * The shadow root of the body `item` shows, which holds the body's content
 * with the item's stylesheets, if any.
 */
function bodyOf(item: ProvatiaItem | undefined): ShadowRoot | null | undefined {
  return item?.shadowRoot?.querySelector('[part="body"]')?.shadowRoot;
}

/** The identifier of the choice `item` shows checked, if any. */
function checkedChoice(item: ProvatiaItem | undefined): string | undefined {
  return bodyOf(item)
    ?.querySelector("provatia-choice-interaction")
    ?.shadowRoot?.querySelector<HTMLInputElement>("input:checked")?.dataset[
    "choiceIdentifier"
  ];
}

/** The field of the comment component `element` shows, once shown. */
async function commentField(
  element: ProvatiaPlayer,
): Promise<HTMLTextAreaElement> {
  const comment = await whenShown(element, "provatia-comment");
  return (await whenShown(comment, '[part="field"]')) as HTMLTextAreaElement;
}

/** player/shell#Review not permitted */
test("under the review policy none, the player shows that the attempt is complete, with the test feedback of its end", async () => {
  const review = await reviewOf({ review_policy: "none" }, "ChoiceB");
  const player = (review.getRootNode() as ShadowRoot).host as HTMLElement;
  expect(textOf(player, ".over")).toBe(
    `${ENGLISH.strings.player.over.ended} ${ENGLISH.strings.player.allSaved}`,
  );
  expect(textOf(review, ".qti-test-feedback")).toContain(FINISHED);
  expect(reviewedItems(review)).toEqual([]);
});

test("under the review policy responses, the player shows each item read-only with the candidate's response, and no solution", async () => {
  const review = await reviewOf({ review_policy: "responses" }, "ChoiceB");
  const answered = reviewedItems(review).at(-1);
  await answered?.updateComplete;
  expect(answered?.readOnly).toBe(true);
  expect(checkedChoice(answered)).toBe("ChoiceB");
  expect(review.shadowRoot?.textContent).not.toContain(
    ENGLISH_LATER.review.correct,
  );
  expect(review.shadowRoot?.querySelector('[part="score"]')).toBeNull();
});

/** player/shell#Review with solutions */
test("under the review policy responses_and_solutions, the player shows a choice read-only with the response and the correct one marked, the score, and the feedback as its explanation", async () => {
  const review = await reviewOf(
    { review_policy: "responses_and_solutions" },
    "ChoiceA",
  );
  const [answered, explanation] = reviewedItems(review).slice(-2);
  await answered?.updateComplete;
  await explanation?.updateComplete;
  expect(answered?.readOnly).toBe(true);
  expect(answered?.status).toBe("review");
  expect(checkedChoice(answered)).toBe("ChoiceA");
  const marked = [
    ...(bodyOf(answered)?.querySelectorAll(
      "provatia-choice-interaction small",
    ) ?? []),
  ].map((words) => words.textContent);
  expect(marked).toEqual([
    ENGLISH_LATER.review.response,
    ENGLISH_LATER.review.correct,
  ]);
  expect(bodyOf(answered)?.textContent).not.toContain(WRONG);
  expect(bodyOf(explanation)?.textContent).toContain(WRONG);
  const scores = [
    ...(review.shadowRoot?.querySelectorAll('[part="score"]') ?? []),
  ].map((score) => score.textContent.replace(/\s+/g, " ").trim());
  expect(scores.at(-1)).toBe(ENGLISH_LATER.review.score(0));
});

/** player/shell#Annulled question reviewed */
test("the review says of a question annulled since that everyone has its points, and shows neither its correct answer nor its feedback", async () => {
  // One that ends is of a delivery that no other attempt shares.
  const { attempt, candidateSessionToken } = await startAttemptOf(OPERATIONS, {
    review_policy: "responses_and_solutions",
    endsInSeconds: 3600,
  });
  await moveTo(candidateSessionToken, "I2");
  const element = placePlayer(candidateSessionToken);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceA"]'),
  );
  await endTest(element);
  await whenShown(element, "provatia-review");
  await annulItem(attempt, "I2");
  await expect
    .poll(async () => (await attemptResult(attempt))["annulled_items"])
    .toHaveLength(1);

  const review = await whenShown(
    placePlayer(candidateSessionToken),
    "provatia-review",
  );
  await expect
    .poll(() => textOf(review, '[part="reason"]'))
    .toBe(ENGLISH_LATER.review.annulled);
  const answered = reviewedItems(review).at(-1);
  await answered?.updateComplete;
  expect(checkedChoice(answered)).toBe("ChoiceA");
  expect(textOf(review, '[part="score"]')).toBe(ENGLISH_LATER.review.score(1));
  const said = [review, ...reviewedItems(review)]
    .map((shown) => shown.shadowRoot?.textContent)
    .join();
  expect(said).not.toContain(ENGLISH_LATER.review.correct);
  expect(bodyOf(answered)?.textContent).not.toContain(WRONG);
});

/** player/rendering#Feedback and review asked for again */
test("the review asks again for what of it did not load once the network is back", async () => {
  const { ProvatiaReview } = await loadLaterComponents(ENGLISH);
  const review = await reviewOf({ review_policy: "responses" }, "ChoiceA");
  if (!(review instanceof ProvatiaReview)) {
    throw new Error("the player shows no review of its own");
  }
  const asking = vi.spyOn(review, "loadAgain");
  window.dispatchEvent(new Event("online"));
  expect(asking).toHaveBeenCalledTimes(1);
});

/** player/shell#Drawing in review */
test("the review shows a drawing as the candidate drew it", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS, {
    review_policy: "responses",
  });
  await moveTo(candidateSessionToken, "I3");
  const element = placePlayer(candidateSessionToken);
  const canvas = (await whenShown(element, "canvas")) as HTMLCanvasElement;
  await expect.poll(() => canvas.ariaDisabled).toBeNull();
  const blank = canvas.toDataURL();
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  const drawn = canvas.toDataURL();
  expect(drawn).not.toBe(blank);
  await endTest(element);
  const review = await whenShown(element, "provatia-review");
  const reviewed = (await whenShown(review, "canvas")) as HTMLCanvasElement;
  await expect.poll(() => reviewed.toDataURL()).toBe(drawn);
});

/** player/shell#Review with supports */
test("the review shows its items at the magnification the PNP document activates, with the glossary entries the kernel returns", async () => {
  // The operations package holds no catalog, so the review the kernel
  // returns is given a term of each item that refers to a glossary entry.
  interceptRequests(
    ({ method, url }) => method === "GET" && url.endsWith("/review"),
    async (send) => {
      const review = (await (await send()).json()) as {
        items: { markup: string }[];
      };
      return jsonResponse({
        ...review,
        items: review.items.map((item) => ({
          ...item,
          markup: item.markup.replace(
            "</qti-item-body>",
            '<p>Mars has an <span data-catalog-idref="orbit">orbit</span>.</p></qti-item-body>',
          ),
          catalog_cards: [
            {
              document: { kind: "item" },
              catalog: "orbit",
              card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="glossary-on-screen"><qti-html-content>The path a planet takes around the Sun.</qti-html-content></qti-card>',
            },
          ],
        })),
      });
    },
  );
  const review = await reviewOf(
    {
      review_policy: "responses",
      pnpDocument: pnpDocument(
        '<magnification><all-content zoom-amount="2"/></magnification><glossary-on-screen/><activate-at-initialization-set><magnification/><glossary-on-screen/></activate-at-initialization-set>',
      ),
    },
    "ChoiceB",
  );
  const [reviewed] = reviewedItems(review);
  if (!reviewed) {
    throw new Error("the review shows no item");
  }
  // The item renders its glossary after the review's heading shows.
  const term = await whenShown(reviewed, '[data-support="glossary-on-screen"]');
  const definition = bodyOf(reviewed)?.querySelector(
    '[data-provatia-card="glossary-on-screen"]',
  );
  if (!definition) {
    throw new Error("the reviewed item shows no glossary definition");
  }
  expect(getComputedStyle(reviewed).zoom).toBe("2");
  expect(definition.checkVisibility()).toBe(false);
  await userEvent.click(term);
  expect(definition.checkVisibility()).toBe(true);
  expect(definition.textContent.trim()).toBe(
    "The path a planet takes around the Sun.",
  );
});

/** player/shell#Comment allowed */
test("where the item allows comments, the player saves the candidate's comment and shows it on returning to the item", async () => {
  const element: ProvatiaPlayer = await openPlayer(OPERATIONS);
  const comment = "Question 2 has two correct answers";
  await userEvent.fill(await commentField(element), comment);
  await userEvent.click(await whenShown(element, '[part="save"]'));
  await expect
    .poll(async () =>
      (await commentField(element))
        .closest('[part="comment"]')
        ?.querySelector('[role="status"]')
        ?.textContent.trim(),
    )
    .toBe(ENGLISH_LATER.comment.saved);
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  await userEvent.click(await whenShown(element, '[part="previous"]'));
  await expect
    .poll(async () => (await commentField(element)).value)
    .toBe(comment);
});

test("a comment the candidate leaves without pressing Save is saved with its item, and the next item's field is empty", async () => {
  const element: ProvatiaPlayer = await openPlayer(OPERATIONS);
  const comment = "The picture is missing";
  await userEvent.fill(await commentField(element), comment);
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  expect((await commentField(element)).value).toBe("");
  await userEvent.click(await whenShown(element, '[part="previous"]'));
  await expect
    .poll(async () => (await commentField(element)).value)
    .toBe(comment);
});

/** player/shell#Comment typed as the candidate goes on */
test("a comment whose field keeps the focus as the candidate goes on, as with a screen reader's press, is sent before the move", async () => {
  const requests = recordRequests();
  const element: ProvatiaPlayer = await openPlayer(OPERATIONS);
  await userEvent.click(await commentField(element));
  await userEvent.keyboard("The picture is missing");
  (await whenShown(element, '[part="next"]')).click();
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  expect(
    requests()
      .filter(({ method }) => method === "POST" || method === "PUT")
      .map(({ url }) => url.slice(url.lastIndexOf("/") + 1)),
  ).toEqual(["comment", "moves"]);
});

/** player/shell#Comment typed as a break of another page starts */
test("a comment being typed as another page starts a break is saved once the candidate returns, and is in its field", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  const element: ProvatiaPlayer = placePlayer(candidateSessionToken);
  const comment = "The picture is missing";
  await userEvent.click(await commentField(element));
  await userEvent.keyboard(comment);
  const client = await candidateClient(candidateSessionToken);
  await client.takeBreak({ save: crypto.randomUUID() as SaveId });
  (await whenShown(element, '[part="return"]')).click();
  await expect
    .poll(async () => (await client.item()).comment, {
      timeout: LIMIT_WAIT_MILLISECONDS,
    })
    .toBe(comment);
  expect((await commentField(element)).value).toBe(comment);
});

/** player/shell#Comment typed as the attempt ends */
test("a comment being typed as the attempt ends is told as not saved, and the end is not told as all saved", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const element: ProvatiaPlayer = placePlayer(candidateSessionToken);
  await userEvent.click(await commentField(element));
  await userEvent.keyboard("The picture is missing");
  const completed = nextEvent<AttemptCompletedEvent>(
    element,
    AttemptCompletedEvent.type,
  );
  await (await candidateClient(candidateSessionToken)).end();
  expect((await completed).allSaved).toBe(false);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.unsaved.comment({ first: 1, last: 1 })]);
});

/** player/shell#Comment typed as the time runs out */
test(
  "a comment being typed in the last 5 seconds until the delivery's end is in the result",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { attempt, candidateSessionToken } = await startAttemptOf(
      OPERATIONS,
      { endsInSeconds: ENDING_SECONDS },
    );
    const element: ProvatiaPlayer = placePlayer(candidateSessionToken);
    let isAllSaved: boolean | undefined;
    element.addEventListener(AttemptCompletedEvent.type, ({ allSaved }) => {
      isAllSaved = allSaved;
    });
    await userEvent.click(await commentField(element));
    await userEvent.keyboard("The picture is missing");
    await expect
      .poll(() => isAllSaved, { timeout: LIMIT_WAIT_MILLISECONDS })
      .toBe(true);
    const { items } = (await attemptResult(attempt)) as {
      items: { comment: string | null }[];
    };
    expect(items[0]?.comment).toBe("The picture is missing");
  },
);
