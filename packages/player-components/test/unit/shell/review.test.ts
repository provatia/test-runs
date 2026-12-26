import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { ReviewedItem } from "@provatia/kernel-client";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";

import { reviewOf } from "../../../samples/attempts.ts";
import { itemMarkup, RESPONSE_DECLARATION } from "../../../samples/items.ts";
import {
  type AttemptReview,
  type ItemKey,
  type ProvatiaItem,
  type ResponseId,
} from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { bodyRoot, placeInPage } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** The response the reviewed item declares. */
const RESPONSE = "RESPONSE" as ResponseId;

/** The explanation of {@link RED_PLANET}. */
const EXPLANATION = "Mars has two moons.";

/**
 * An item of two choices, with its inline feedback for the right one, and
 * its explanation in a feedback block.
 */
const RED_PLANET = itemMarkup(
  `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice></qti-choice-interaction><p>Mars is the red planet<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="right" show-hide="show">, as you chose</qti-feedback-inline>.</p><qti-feedback-block outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show"><qti-content-body><p>${EXPLANATION}</p></qti-content-body></qti-feedback-block>`,
  RESPONSE_DECLARATION,
);

/** The item `item`, the question `number`, where a review shows no solution. */
function reviewed(item: string, number: number): ReviewedItem {
  return {
    item: item as ItemKey,
    number,
    markup: RED_PLANET,
    stimuli: [],
    portable_custom_interactions: [],
    responses: {},
  };
}

/** A review component showing `shown`, placed in the page until the test ends. */
async function placeReview(
  shown: AttemptReview,
): Promise<HTMLElementTagNameMap["provatia-review"]> {
  const element = document.createElement("provatia-review");
  element.base = "https://kernel.example";
  element.review = shown;
  placeInPage(element);
  await element.updateComplete;
  for (const item of element.shadowRoot?.querySelectorAll("provatia-item") ??
    []) {
    await item.updateComplete;
  }
  return element;
}

/** The identifier of the choice `item` shows checked, if any. */
function checkedChoice(item: ProvatiaItem | undefined): string | undefined {
  if (item === undefined) {
    return undefined;
  }
  const checked = bodyRoot(item)
    .querySelector("provatia-choice-interaction")
    ?.shadowRoot?.querySelector<HTMLInputElement>("input:checked");
  return checked?.dataset["choiceIdentifier"];
}

/** player/shell#Explanation after the answer */
test("the review shows each item read-only with the candidate's response and its inline feedback, the item with its correct response, the score, and last the explanation", async () => {
  const element = await placeReview(
    reviewOf([
      {
        item: "I1" as ItemKey,
        number: 1,
        markup: RED_PLANET,
        stimuli: [],
        portable_custom_interactions: [],
        responses: { [RESPONSE]: { base: { identifier: "ChoiceA" } } },
        correct_responses: { [RESPONSE]: { base: { identifier: "ChoiceB" } } },
        outcomes: {
          SCORE: { base: { float: 0 } },
          MAXSCORE: { base: { float: 1 } },
        },
      },
    ]),
  );
  const [answered, correct, explanation] = [
    ...(element.shadowRoot?.querySelectorAll("provatia-item") ?? []),
  ];
  expect(answered?.readOnly).toBe(true);
  expect(correct?.readOnly).toBe(true);
  expect(explanation?.readOnly).toBe(true);
  expect(checkedChoice(answered)).toBe("ChoiceA");
  expect(checkedChoice(correct)).toBe("ChoiceB");
  const text = (item: ProvatiaItem | undefined) =>
    item === undefined ? "" : bodyRoot(item).textContent.replace(/\s+/g, " ");
  expect(text(answered)).toContain("Mars is the red planet, as you chose.");
  expect(text(answered)).not.toContain(EXPLANATION);
  expect(text(correct)).not.toContain(EXPLANATION);
  expect(text(explanation).trim()).toBe(EXPLANATION);
  expect(
    [...(element.shadowRoot?.querySelectorAll("h3") ?? [])].map(
      (heading) => heading.textContent,
    ),
  ).toEqual(["Your answer", "Correct answer", "Explanation"]);
  expect(
    element.shadowRoot
      ?.querySelector('[part="score"]')
      ?.textContent.replace(/\s+/g, " ")
      .trim(),
  ).toBe("Score: 0 of 1");
});

/** player/shell#Question asked in a feedback block */
test("a feedback block that holds an interaction stays in the question, as the candidate answered it and with the correct response, and out of the explanation", async () => {
  const element = await placeReview(
    reviewOf([
      {
        item: "I1" as ItemKey,
        number: 1,
        markup: RED_PLANET.replace(
          /<qti-choice-interaction.*<\/qti-choice-interaction>/u,
          '<qti-feedback-block outcome-identifier="STEP" identifier="two" show-hide="show"><qti-content-body><p>Which planet is red?</p>$&</qti-content-body></qti-feedback-block>',
        ),
        stimuli: [],
        portable_custom_interactions: [],
        responses: { [RESPONSE]: { base: { identifier: "ChoiceA" } } },
        correct_responses: { [RESPONSE]: { base: { identifier: "ChoiceB" } } },
      },
    ]),
  );
  const items = [
    ...(element.shadowRoot?.querySelectorAll("provatia-item") ?? []),
  ];
  expect(items.map(checkedChoice)).toEqual(["ChoiceA", "ChoiceB", undefined]);
  expect(
    items.map((item) => [
      bodyRoot(item).textContent.includes("Which planet is red?"),
      bodyRoot(item).textContent.includes(EXPLANATION),
    ]),
  ).toEqual([
    [true, false],
    [true, false],
    [false, true],
  ]);
});

/** player/shell#Question without a correct response in review */
test("the review shows no correct answer of a question that has none, and shows its score and its explanation", async () => {
  const element = await placeReview(
    reviewOf([
      {
        item: "I1" as ItemKey,
        number: 1,
        markup: RED_PLANET,
        stimuli: [],
        portable_custom_interactions: [],
        responses: { [RESPONSE]: { base: { identifier: "ChoiceA" } } },
        correct_responses: { [RESPONSE]: { base: null } },
        outcomes: { SCORE: { base: { float: 4 } } },
      },
    ]),
  );
  expect(
    [...(element.shadowRoot?.querySelectorAll("h3") ?? [])].map(
      (heading) => heading.textContent,
    ),
  ).toEqual(["Your answer", "Explanation"]);
  expect(element.shadowRoot?.querySelectorAll("provatia-item")).toHaveLength(2);
  expect(
    element.shadowRoot?.querySelector('[part="score"]')?.textContent,
  ).toContain("Score: 4");
});

/**
 * What the review `shown` says of awaited scores, in reading order: its
 * notice, and beside each question what stands in the place of its score.
 */
async function saidOfScores(shown: AttemptReview) {
  const { shadowRoot } = await placeReview(shown);
  return [
    ...(shadowRoot?.querySelectorAll(".provatia-notice, header") ?? []),
  ].map((said) =>
    (said.localName === "header" ? said.querySelector("p") : said)?.textContent
      .replace(/\s+/gu, " ")
      .trim(),
  );
}

/** player/shell#Essay reviewed before it is marked */
test("while a score is awaited, the review says so above the questions and in the place of that score alone", async () => {
  const solutions = { correct_responses: { [RESPONSE]: { base: null } } };
  const review = reviewOf([
    {
      ...reviewed("ESSAY", 1),
      ...solutions,
      outcomes: {},
      unsettled_outcomes: ["SCORE"],
    },
    {
      ...reviewed("CHOICE", 2),
      ...solutions,
      outcomes: { SCORE: { base: { float: 1 } } },
      unsettled_outcomes: [],
    },
    {
      ...reviewed("QUESTIONNAIRE", 3),
      ...solutions,
      outcomes: {},
      unsettled_outcomes: [],
    },
  ]);
  expect(
    await saidOfScores({
      ...review,
      result_status: "pending_external_scoring",
    }),
  ).toEqual([
    "Some answers are still to be marked, so this page may change.",
    "Awaiting a mark",
    "Score: 1",
    undefined,
  ]);
});

/** player/shell#Review without scores before an essay is marked */
test("a review that shows no scores says nothing of one that is awaited, nor does that of a final result", async () => {
  const scored = {
    ...reviewed("CHOICE", 1),
    outcomes: { SCORE: { base: { float: 1 } } },
  };
  expect(await saidOfScores(reviewOf([scored]))).toEqual(["Score: 1"]);
  expect(
    await saidOfScores({
      ...reviewOf([reviewed("ESSAY", 1)]),
      result_status: "pending_external_scoring",
      review_policy: "responses",
    }),
  ).toEqual([undefined]);
});

/** player/shell#Review after a question passed over */
test("the review numbers the questions as the test does, and says which it leaves out, and why", async () => {
  const element = await placeReview(
    reviewOf(
      [reviewed("I1", 1), { ...reviewed("I3", 3), last_number: 12 }],
      [2, 14],
      [13],
    ),
  );
  const questions = [
    ...(element.shadowRoot?.querySelectorAll("article") ?? []),
  ].map((question) => [
    question.querySelector("h2")?.textContent.trim(),
    question.querySelector("provatia-item") === null &&
      question.querySelector("p")?.textContent.trim(),
  ]);
  expect(questions).toEqual([
    ["Question 1", false],
    ["Question 2", "Not opened"],
    ["Questions 3 to 12", false],
    ["Question 13", "Not shown here"],
    ["Question 14", "Not opened"],
  ]);
});

test("a review of no item shows the test feedback alone", async () => {
  const shown = await placeReview(reviewOf([]));
  await shown.shadowRoot?.querySelector("provatia-test-feedback")
    ?.updateComplete;
  expect(shown.shadowRoot?.querySelector("provatia-item")).toBeNull();
  const feedback = findThroughShadowRoots(shown, ".qti-test-feedback");
  expect(feedback?.textContent).toBe("You have finished the planets test.");
});

test("the review shows its items with the supports turned on and the catalog cards the kernel returns with them", async () => {
  const element = document.createElement("provatia-review");
  element.base = "https://kernel.example";
  element.supports = turnedOn(
    ["magnification", "glossary-on-screen"],
    '<magnification><all-content zoom-amount="2"/></magnification>',
  );
  element.review = reviewOf([
    {
      item: "MARS" as ItemKey,
      number: 1,
      markup: itemMarkup(
        '<p>Mars has an <span data-catalog-idref="orbit">orbit</span>.</p>',
      ),
      stimuli: [],
      responses: {},
      portable_custom_interactions: [],
      catalog_cards: [
        {
          document: { kind: "item" },
          catalog: "orbit",
          card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="glossary-on-screen"><qti-html-content>The path a planet takes around the Sun.</qti-html-content></qti-card>',
        },
      ],
    },
  ]);
  placeInPage(element);
  await element.updateComplete;
  const item = element.shadowRoot?.querySelector("provatia-item");
  if (!item) {
    throw new Error("the review shows no item");
  }
  await item.updateComplete;
  expect(getComputedStyle(item).zoom).toBe("2");
  const control = bodyRoot(item)
    .querySelector('[data-support="glossary-on-screen"]')
    ?.shadowRoot?.querySelector("button");
  const definition = bodyRoot(item).querySelector(
    '[data-provatia-card="glossary-on-screen"]',
  );
  if (!control || !definition) {
    throw new Error("the review shows no glossary control or definition");
  }
  expect(definition.checkVisibility()).toBe(false);
  control.click();
  expect(definition.checkVisibility()).toBe(true);
  expect(definition.textContent.trim()).toBe(
    "The path a planet takes around the Sun.",
  );
});
