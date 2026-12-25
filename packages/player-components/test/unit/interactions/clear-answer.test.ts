// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";

import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { partOf, placeInteraction, type Placement } from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

/** An interaction, and how a candidate answers it by the keyboard. */
interface Question {
  readonly tag:
    | "provatia-choice-interaction"
    | "provatia-hotspot-interaction"
    | "provatia-hottext-interaction"
    | "provatia-match-interaction"
    | "provatia-order-interaction"
    | "provatia-slider-interaction";
  readonly interaction: string;
  readonly baseType: string;
  readonly cardinality: "single" | "multiple" | "ordered";
  /** The control that holds the answer, and the key that gives it there. */
  readonly holder: string;
  readonly key: string;
}

const CHOICE: Question = {
  tag: "provatia-choice-interaction",
  interaction:
    '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction>',
  baseType: "identifier",
  cardinality: "single",
  holder: '[data-choice-identifier="B"]',
  key: " ",
};

/** The responses of an attempt in which {@link CHOICE} is answered with `B`. */
const ANSWERED = { RESPONSE: { base: { identifier: "B" } } };

/** A match interaction of statements, each true or false. */
function statements(count: number, attributes = ""): Question {
  const rows = Array.from(
    { length: count },
    (_, index) =>
      `<qti-simple-associable-choice identifier="S${String(index + 1)}" match-max="1" ${attributes}>Statement ${String(index + 1)}</qti-simple-associable-choice>`,
  );
  const answers = ["T", "F"].map(
    (identifier) =>
      `<qti-simple-associable-choice identifier="${identifier}" match-max="0">${identifier}</qti-simple-associable-choice>`,
  );
  return {
    tag: "provatia-match-interaction",
    interaction: `<qti-match-interaction response-identifier="RESPONSE" max-associations="0">${[
      rows,
      answers,
    ]
      .map(
        (set) => `<qti-simple-match-set>${set.join("")}</qti-simple-match-set>`,
      )
      .join("")}</qti-match-interaction>`,
    baseType: "directedPair",
    cardinality: "multiple",
    holder: '[data-pair="S1 F"]',
    key: "{Enter}",
  };
}

/** An order of every choice, whose first the candidate moves down. */
const ORDER: Question = {
  tag: "provatia-order-interaction",
  interaction:
    '<qti-order-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice><qti-simple-choice identifier="C">Earth</qti-simple-choice></qti-order-interaction>',
  baseType: "identifier",
  cardinality: "ordered",
  holder: "#down-0",
  key: "{Enter}",
};

/** The interactions whose answer one press gives again. */
const QUESTIONS: readonly Question[] = [
  CHOICE,
  {
    tag: "provatia-hottext-interaction",
    interaction:
      '<qti-hottext-interaction response-identifier="RESPONSE" max-choices="1"><p>Mars has <qti-hottext identifier="A">two</qti-hottext> <qti-hottext identifier="B">moons</qti-hottext>.</p></qti-hottext-interaction>',
    baseType: "identifier",
    cardinality: "single",
    holder: '[data-choice-identifier="B"]',
    key: "{Enter}",
  },
  {
    tag: "provatia-hotspot-interaction",
    interaction:
      '<qti-hotspot-interaction response-identifier="RESPONSE" max-choices="1"><img src="/orbits.svg" alt="Two planets" width="400" height="200"/><qti-hotspot-choice identifier="A" shape="circle" coords="140,100,30" hotspot-label="Mercury"/><qti-hotspot-choice identifier="B" shape="circle" coords="240,100,30" hotspot-label="Earth"/></qti-hotspot-interaction>',
    baseType: "identifier",
    cardinality: "multiple",
    holder: '[data-choice-identifier="B"]',
    key: "{Enter}",
  },
  {
    tag: "provatia-slider-interaction",
    interaction:
      '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="10"/>',
    baseType: "integer",
    cardinality: "single",
    holder: "input",
    key: "{ArrowRight}",
  },
];

/**
 * The interaction of `question`, with a paragraph beneath it, placed as `shown`
 * asks: where the paragraph stands, what holds the answer, what a screen reader
 * is told, and the control that clears it, which `isOffered` tells the
 * candidate sees.
 */
async function placeQuestion(question: Question, shown?: Placement) {
  const { baseType, cardinality, holder, interaction, tag } = question;
  const placed = await placeInteraction(
    itemMarkup(
      `${interaction}<p>The next question.</p>`,
      `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="${baseType}"/>`,
    ),
    tag,
    shown,
  );
  const { component } = placed;
  if (component.querySelector("img") !== null) {
    await standInImages(component);
  }
  const clear = () =>
    component.shadowRoot?.querySelector<HTMLElement>(".clear") ?? undefined;
  return {
    ...placed,
    clear,
    isOffered: () => clear()?.checkVisibility({ visibilityProperty: true }),
    held: () =>
      component.querySelector<HTMLElement>(holder) ??
      partOf(component, holder, "control of the answer"),
    told: () => partOf(component, ".told", "status").textContent.trim(),
    beneath: () => component.nextElementSibling?.getBoundingClientRect().top,
  };
}

/**
 * player/rendering#Answer cleared
 * player/rendering#Place of the control that clears
 */
test.each(QUESTIONS)(
  "an answer to a $tag is cleared by the control beneath it, which goes to what held the answer and moves nothing on the page",
  async (question) => {
    const { component, reported, clear, isOffered, held, told, beneath } =
      await placeQuestion(question);
    const place = beneath();
    expect(isOffered()).toBe(false);
    held().focus();
    await userEvent.keyboard(question.key);
    await component.updateComplete;
    const none =
      question.cardinality === "single" ? { base: null } : { list: null };
    expect(reported.get("RESPONSE")).not.toEqual(none);
    expect(isOffered()).toBe(true);
    expect(beneath()).toBe(place);
    clear()?.focus();
    // The second press would give the answer again where the focus goes.
    await userEvent.keyboard("{Enter}{Enter}");
    await component.updateComplete;
    expect(reported.get("RESPONSE")).toEqual(none);
    expect(isOffered()).toBe(false);
    expect(focusedElement()).toBe(held());
    expect(told()).toBe("Your answer is cleared.");
    expect(beneath()).toBe(place);
  },
);

/**
 * player/rendering#Statements cleared by a slip
 * player/rendering#Order cleared
 */
test.each([statements(2), ORDER])(
  "an answer to a $tag that is cleared is restored by the same control, until the next answer",
  async (question) => {
    const { component, reported, clear, held, told, beneath } =
      await placeQuestion(question);
    const place = beneath();
    const words = () => clear()?.textContent.trim();
    const order = () =>
      [...(component.shadowRoot?.querySelectorAll("ol > li") ?? [])].map(
        (row) => row.getAttribute("data-choice-identifier"),
      );
    const presented = order();
    held().focus();
    await userEvent.keyboard(question.key);
    await component.updateComplete;
    const answer = reported.get("RESPONSE");
    const arranged = order();
    expect(words()).toBe("Clear my answer");

    clear()?.focus();
    // The second press would restore the answer at once.
    await userEvent.keyboard("{Enter}{Enter}");
    await component.updateComplete;
    expect(reported.get("RESPONSE")).toEqual({ list: null });
    expect(order()).toEqual(presented);
    expect(focusedElement()).toBe(clear());
    expect(words()).toBe("Bring my answer back");
    expect(told()).toBe("Your answer is cleared.");
    expect(beneath()).toBe(place);

    const control = partOf(component, ".clear", "control that clears");
    await userEvent.click(control);
    expect(reported.get("RESPONSE")).toEqual(answer);
    expect(order()).toEqual(arranged);
    expect(words()).toBe("Clear my answer");
    expect(told()).toBe("Your answer is back.");
    expect(beneath()).toBe(place);

    await userEvent.dblClick(control);
    expect(reported.get("RESPONSE")).toEqual({ list: null });
    held().focus();
    await userEvent.keyboard(question.key);
    await component.updateComplete;
    expect(words()).toBe("Clear my answer");
  },
);

test("an answer is cleared by a press of the pointer, which leaves the page where it is", async () => {
  await resizeViewport(390, 400);
  const question = statements(8);
  const { component, reported, clear, held } = await placeQuestion(question);
  await userEvent.click(held());
  await component.updateComplete;
  clear()?.scrollIntoView({ block: "end" });
  const scrolled = window.scrollY;
  expect(scrolled).toBeGreaterThan(0);
  await userEvent.click(partOf(component, ".clear", "control that clears"));
  expect(reported.get("RESPONSE")).toEqual({ list: null });
  expect(window.scrollY).toBe(scrolled);
});

/** player/rendering#Answer that a minimum asks for */
test.each([
  [
    "a choice interaction with a minimum",
    {
      ...CHOICE,
      interaction: CHOICE.interaction.replace(
        "max-choices",
        'min-choices="1" max-choices',
      ),
    },
  ],
  [
    "a match interaction whose choices ask for a match",
    statements(2, 'match-min="1"'),
  ],
  [
    "a choice interaction of several choices, each of which is taken back by itself",
    {
      ...CHOICE,
      cardinality: "multiple" as const,
      interaction: CHOICE.interaction.replace(
        'max-choices="1"',
        'max-choices="2"',
      ),
    },
  ],
])("%s has no control that clears the answer", async (_, question) => {
  const { clear } = await placeQuestion(question);
  expect(clear()).toBeUndefined();
});

test("a choice interaction whose answer is final once chosen has no control that clears it", async () => {
  const { item, component, clear, held } = await placeQuestion(CHOICE);
  expect(clear()).toBeDefined();
  item.finalOnceChosen = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(clear()).toBeUndefined();
  await userEvent.click(held());
  await component.updateComplete;
  expect(clear()).toBeUndefined();
});

/** player/rendering#Answer that is taken no more */
test("the control that clears the answer goes as the item closes, and its place stays; a review has neither", async () => {
  const { item, component, isOffered, beneath } = await placeQuestion(CHOICE, {
    responses: ANSWERED,
  });
  const place = beneath();
  expect(isOffered()).toBe(true);
  item.readOnly = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(isOffered()).toBe(false);
  expect(beneath()).toBe(place);
  item.remove();
  const review = await placeQuestion(CHOICE, {
    responses: ANSWERED,
    readOnly: true,
  });
  expect(review.clear()).toBeUndefined();
});

/** player/rendering#Focus on a control that goes */
test.each([
  ...[...QUESTIONS, statements(2)].map((question) => ({
    question,
    next: question.holder,
  })),
  { question: ORDER, next: "#up-1" },
])(
  "as a $question.tag closes, the focus goes from the control beneath it to what holds the answer, or else to the first control",
  async ({ question, next }) => {
    const { item, component, reported, clear, held, isOffered } =
      await placeQuestion(question);
    held().focus();
    await userEvent.keyboard(question.key);
    await component.updateComplete;
    clear()?.focus();
    expect(isOffered()).toBe(true);
    const recorded: Record<string, QtiValue> = Object.fromEntries(reported);
    item.responses = recorded;
    item.readOnly = true;
    await item.updateComplete;
    await component.updateComplete;
    expect(isOffered()).toBe(false);
    expect(focusedElement()).toBe(
      component.querySelector(next) ??
        partOf(component, next, "control that takes the focus"),
    );
  },
);

test("while answer masking is on, a choice whose selection is cleared stays shown, with the focus on it", async () => {
  const { component, clear, held } = await placeQuestion(CHOICE, {
    responses: ANSWERED,
    supports: turnedOn(["answer-masking"]),
  });
  clear()?.focus();
  await userEvent.keyboard("{Enter}");
  await component.updateComplete;
  expect(component.shadowRoot?.querySelector('[data-reveal="B"]')).toBeNull();
  expect(
    component.shadowRoot?.querySelector('[data-reveal="A"]'),
  ).not.toBeNull();
  expect(focusedElement()).toBe(held());
});
