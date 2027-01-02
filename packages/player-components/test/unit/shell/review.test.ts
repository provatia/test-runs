import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue, ReviewedItem } from "@provatia/kernel-client";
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

/** The items that the review `element` shows, each as it was given. */
function itemsOf(element: HTMLElement): ProvatiaItem[] {
  return [...(element.shadowRoot?.querySelectorAll("provatia-item") ?? [])];
}

/** The headings within the questions of the review `element`. */
function headingsOf(element: HTMLElement): string[] {
  return [...(element.shadowRoot?.querySelectorAll("h3") ?? [])].map(
    (heading) => heading.textContent.trim(),
  );
}

/** What `item` shows, on one line. */
function textOf(item: ProvatiaItem | undefined): string {
  return item === undefined
    ? ""
    : bodyRoot(item).textContent.replace(/\s+/g, " ").trim();
}

/** The control of each choice that `item` shows. */
function choicesOf(item: ProvatiaItem | undefined): HTMLInputElement[] {
  const interaction =
    item && bodyRoot(item).querySelector("provatia-choice-interaction");
  return [...(interaction?.shadowRoot?.querySelectorAll("input") ?? [])];
}

/** player/shell#Explanation after the answer */
test("the review shows an item read-only with the candidate's response and its inline feedback, the score, and last the explanation", async () => {
  const element = await placeReview(
    reviewOf([
      {
        ...reviewed("I1", 1),
        responses: { [RESPONSE]: { base: { identifier: "ChoiceA" } } },
        correct_responses: { [RESPONSE]: { base: { identifier: "ChoiceB" } } },
        outcomes: {
          SCORE: { base: { float: 0 } },
          MAXSCORE: { base: { float: 1 } },
        },
      },
    ]),
  );
  const [answered, explanation, ...others] = itemsOf(element);
  expect(others).toEqual([]);
  expect(answered?.readOnly).toBe(true);
  expect(explanation?.readOnly).toBe(true);
  expect(choicesOf(answered).map(({ checked }) => checked)).toEqual([
    true,
    false,
  ]);
  expect(textOf(answered)).toContain("Mars is the red planet, as you chose.");
  expect(textOf(answered)).not.toContain(EXPLANATION);
  expect(textOf(explanation)).toBe(EXPLANATION);
  expect(headingsOf(element)).toEqual(["Explanation"]);
  expect(
    element.shadowRoot
      ?.querySelector('[part="score"]')
      ?.textContent.replace(/\s+/g, " ")
      .trim(),
  ).toBe("Score: 0 of 1");
});

/** player/rendering#Recordings in a review */
test("the recordings of reviewed questions that started by themselves are silent, each with the browser's controls", async () => {
  const markup = itemMarkup(
    `<audio src="/orbit.wav" autoplay="true" loop="true"/>`,
  );
  const element = await placeReview(
    reviewOf([
      { ...reviewed("I1", 1), markup },
      { ...reviewed("I2", 2), markup },
    ]),
  );
  const recordings = itemsOf(element).map((item) =>
    bodyRoot(item).querySelector("audio"),
  );
  expect(
    recordings.map((audio) => [audio?.controls, audio?.autoplay, audio?.loop]),
  ).toEqual([
    [true, false, false],
    [true, false, false],
  ]);
  expect(
    itemsOf(element).map((item) =>
      bodyRoot(item).querySelector("provatia-media-start"),
    ),
  ).toEqual([null, null]);
});

/** player/shell#Choice reviewed */
/** player/shell#Several choices reviewed */
test.for<{
  readonly cardinality: "single" | "multiple";
  readonly chosen: readonly string[];
  readonly correct: readonly string[];
  readonly names: readonly string[];
}>([
  {
    cardinality: "single",
    chosen: ["Venus"],
    correct: ["Mars"],
    names: ["Venus Your answer", "Mars Correct answer", "Earth"],
  },
  {
    cardinality: "multiple",
    chosen: ["Mars", "Venus"],
    correct: ["Earth", "Mars"],
    names: [
      "Venus Your answer",
      "Mars Your answer, correct",
      "Earth Correct answer",
    ],
  },
])(
  "a choice of $cardinality cardinality is reviewed once, each choice named with what it is",
  async ({ cardinality, chosen, correct, names }) => {
    const choices = ["Venus", "Mars", "Earth"].map(
      (planet) =>
        `<qti-simple-choice identifier="${planet}">${planet}</qti-simple-choice>`,
    );
    const valueOf = (planets: readonly string[]): QtiValue =>
      cardinality === "single"
        ? { base: { identifier: planets[0] ?? "" } }
        : { list: { identifier: [...planets] } };
    const element = await placeReview(
      reviewOf([
        {
          ...reviewed("I1", 1),
          markup: itemMarkup(
            `<qti-choice-interaction response-identifier="RESPONSE" max-choices="${cardinality === "single" ? "1" : "0"}">${choices.join("")}</qti-choice-interaction>`,
            `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="identifier"/>`,
          ),
          responses: { [RESPONSE]: valueOf(chosen) },
          correct_responses: { [RESPONSE]: valueOf(correct) },
        },
      ]),
    );
    const [item, ...others] = itemsOf(element);
    expect(others).toEqual([]);
    expect(headingsOf(element)).toEqual([]);
    for (const [index, choice] of choicesOf(item).entries()) {
      await expect.element(choice).toHaveAccessibleName(names[index]);
    }
    expect(choicesOf(item)).toHaveLength(names.length);
  },
);

/** player/shell#Pairs reviewed */
test("an item of pairs is reviewed once where the kernel says that they are right, and else again with the correct ones", async () => {
  const terms = (names: readonly string[]) =>
    names
      .map(
        (name) =>
          `<qti-simple-associable-choice identifier="${name}" match-max="1">${name}</qti-simple-associable-choice>`,
      )
      .join("");
  const markup = itemMarkup(
    `<qti-match-interaction response-identifier="RESPONSE" max-associations="2"><qti-simple-match-set>${terms(["Mars", "Venus"])}</qti-simple-match-set><qti-simple-match-set>${terms(["red", "white"])}</qti-simple-match-set></qti-match-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
  );
  const correct: [string, string][] = [
    ["Mars", "red"],
    ["Venus", "white"],
  ];
  const wrong: [string, string][] = [
    ["Mars", "white"],
    ["Venus", "red"],
  ];
  const element = await placeReview(
    reviewOf(
      [correct.toReversed(), wrong].map((pairs, index) => ({
        ...reviewed(`I${String(index + 1)}`, index + 1),
        markup,
        responses: { [RESPONSE]: { list: { directedPair: pairs } } },
        correct: pairs !== wrong,
        correct_responses: { [RESPONSE]: { list: { directedPair: correct } } },
      })),
    ),
  );
  expect(headingsOf(element)).toEqual([
    "Your answer, correct",
    "Your answer",
    "Correct answer",
  ]);
  expect(itemsOf(element).map(({ status }) => status)).toEqual([
    "review",
    "review",
    "solution",
  ]);
});

/** player/shell#Question asked in a feedback block */
test("a feedback block that holds an interaction stays in the question, and out of the explanation", async () => {
  const element = await placeReview(
    reviewOf([
      {
        ...reviewed("I1", 1),
        markup: RED_PLANET.replace(
          /<qti-choice-interaction.*<\/qti-choice-interaction>/u,
          '<qti-feedback-block outcome-identifier="STEP" identifier="two" show-hide="show"><qti-content-body><p>Which planet is red?</p>$&</qti-content-body></qti-feedback-block>',
        ),
        responses: { [RESPONSE]: { base: { identifier: "ChoiceA" } } },
        correct_responses: { [RESPONSE]: { base: { identifier: "ChoiceB" } } },
      },
    ]),
  );
  const [question, explanation] = itemsOf(element);
  expect(textOf(question)).toMatch(
    /^Which planet is red\?.*Venus\s*Your answer.*Mars\s*Correct answer/u,
  );
  expect(textOf(question)).not.toContain(EXPLANATION);
  expect(textOf(explanation)).toBe(EXPLANATION);
});

/** player/shell#Question without a correct response in review */
/** player/shell#Essay reviewed with its points */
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
        maximum_score: 6,
      },
    ]),
  );
  expect(headingsOf(element)).toEqual(["Your answer", "Explanation"]);
  expect(itemsOf(element)).toHaveLength(2);
  expect(element.shadowRoot?.querySelector('[part="score"]')?.textContent).toBe(
    "Score: 4 of 6",
  );
});

/** player/shell#Annulled question reviewed */
test("the review says of an annulled question that everyone has its points, and nothing of right or wrong", async () => {
  const element = await placeReview(
    reviewOf([
      {
        ...reviewed("I1", 1),
        responses: { [RESPONSE]: { base: { identifier: "ChoiceA" } } },
        annulled: true,
        outcomes: { SCORE: { base: { float: 1 } } },
      },
    ]),
  );
  const [answered] = itemsOf(element);
  const said = element.shadowRoot?.querySelector("header")?.children ?? [];
  expect([...said].map(({ textContent }) => textContent.trim())).toEqual([
    "Question 1",
    "This question was annulled: everyone has its points.",
    "Score: 1",
  ]);
  expect(choicesOf(answered).map(({ checked }) => checked)).toEqual([
    true,
    false,
  ]);
  expect(textOf(answered)).not.toContain("Your answer");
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
        '<p>Mars has an <span data-catalog-idref="orbit">orbit</span>.</p><qti-feedback-block outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show"><qti-content-body><p>It takes 687 days.</p></qti-content-body></qti-feedback-block>',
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
  const items = itemsOf(element);
  const [item] = items;
  if (!item) {
    throw new Error("the review shows no item");
  }
  await Promise.all(items.map((shown) => shown.updateComplete));
  expect(items.map((shown) => getComputedStyle(shown).zoom)).toEqual([
    "2",
    "2",
  ]);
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
