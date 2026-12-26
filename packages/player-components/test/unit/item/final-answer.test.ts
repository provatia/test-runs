import type { QtiValue } from "@provatia/kernel-client";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup, RESPONSE_DECLARATION } from "../../../samples/items.ts";
import { ResponseChangedEvent } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

/** The choice interaction of four options, A to D. */
const OPTIONS = `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is red?</qti-prompt>${[
  "A",
  "B",
  "C",
  "D",
]
  .map(
    (option) =>
      `<qti-simple-choice identifier="${option}">${option}</qti-simple-choice>`,
  )
  .join("")}</qti-choice-interaction>`;

/** A question of four options, A to D. */
const QUESTION = itemMarkup(OPTIONS, RESPONSE_DECLARATION);

/** The question of {@link QUESTION}, after a recording played twice. */
const LISTENING = itemMarkup(
  `<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2"><audio src="/v1/assets/grant/root/listening.wav"/></qti-media-interaction>${OPTIONS}`,
  `${RESPONSE_DECLARATION}<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>`,
);

/**
 * An item renderer showing `markup`, whose first option confirmed is
 * final, in the `status` given, and the responses it gives its host.
 */
async function placeFinal(
  status: "interacting" | "closed" = "interacting",
  markup = QUESTION,
) {
  const item = placeItem(markup);
  item.finalOnceChosen = true;
  item.status = status;
  item.answered = status === "closed";
  const given: (QtiValue | undefined)[] = [];
  // The host records each response given, as the player does.
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    given.push(event.value);
    if (event.value !== undefined) {
      item.responses = { ...item.responses, [event.identifier]: event.value };
    }
    item.answered = true;
  });
  await expect
    .poll(() => item.shadowRoot?.querySelector('[part="final-answer"]'))
    .not.toBeNull();
  await item.updateComplete;
  const component = bodyRoot(item).querySelector("provatia-choice-interaction");
  if (component === null) {
    throw new Error("the item shows no choice interaction");
  }
  const inputs = () => [
    ...(component.shadowRoot?.querySelectorAll("input") ?? []),
  ];
  const notice = () =>
    item.shadowRoot
      ?.querySelector('[part="final-answer"] [role="status"]')
      ?.textContent.trim();
  const confirmation = () =>
    item.shadowRoot?.querySelector<HTMLButtonElement>(
      '[part="final-answer"] button',
    );
  return { item, component, given, inputs, notice, confirmation };
}

/** player/accessibility#Final answer that differs by the alphabet of a letter */
test("the confirmation names an option of one letter by its alphabet", async () => {
  const [plain, bold] = ["", ' mathvariant="bold"'].map(
    (variant) =>
      `<math xmlns="http://www.w3.org/1998/Math/MathML"><mi${variant}>v</mi></math>`,
  );
  const { inputs, confirmation } = await placeFinal(
    "interacting",
    QUESTION.replace(">A<", `>${plain ?? ""}<`).replace(
      ">B<",
      `>${bold ?? ""}<`,
    ),
  );
  await expect.poll(() => inputs()[1]?.ariaLabel).toBe("bold v");
  for (const [index, name] of ["v", "bold v"].entries()) {
    inputs()[index]?.click();
    await expect
      .poll(() => confirmation()?.textContent.trim())
      .toBe(`Confirm “${name}” as your final answer`);
  }
});

/** player/shell#Choice confirmed by the keyboard */
test("an option chosen by the arrow keys is given once, after the candidate confirms it, and the others are unavailable", async () => {
  const placed = await placeFinal();
  const { given, inputs, notice, confirmation } = placed;
  expect(notice()).toBe(
    "The first answer you confirm is final: choose an option, then confirm it.",
  );
  inputs()[0]?.focus();
  await userEvent.keyboard("{ArrowDown}");
  expect(inputs()[1]?.checked).toBe(true);
  expect(given).toEqual([]);
  expect(confirmation()?.textContent.trim()).toBe(
    "Confirm “B” as your final answer",
  );
  await userEvent.tab();
  expect(confirmation()?.matches(":focus")).toBe(true);
  await userEvent.keyboard("{Enter}");
  await placed.item.updateComplete;
  await placed.component.updateComplete;
  expect(given).toEqual([{ base: { identifier: "B" } }]);
  expect(notice()).toBe("Your answer is final.");
  expect(confirmation()).toBeNull();
  expect(
    placed.item.shadowRoot?.activeElement?.matches(
      '[part="final-answer"] [role="status"]',
    ),
  ).toBe(true);
  expect(
    inputs().map((input) => [
      input.checked,
      input.getAttribute("aria-disabled"),
    ]),
  ).toEqual([
    [false, "true"],
    [true, null],
    [false, "true"],
    [false, "true"],
  ]);
  inputs()[2]?.click();
  expect(given).toHaveLength(1);
});

/** player/shell#Choice changed before it is confirmed */
test("an option changed before the confirmation gives nothing until the last is confirmed", async () => {
  const { component, given, inputs, confirmation } = await placeFinal();
  inputs()[2]?.click();
  inputs()[1]?.click();
  await component.updateComplete;
  expect(given).toEqual([]);
  confirmation()?.click();
  expect(given).toEqual([{ base: { identifier: "B" } }]);
});

/** player/shell#Final answer after a reload */
test("a closed item whose answer is final shows its answer and no option that can be chosen", async () => {
  const { item, component, inputs, notice, confirmation } =
    await placeFinal("closed");
  item.responses = { RESPONSE: { base: { identifier: "B" } } } as never;
  item.answered = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(notice()).toBe("Your answer is final.");
  expect(confirmation()).toBeNull();
  expect(
    inputs().map((input) => [
      input.checked,
      input.getAttribute("aria-disabled"),
    ]),
  ).toEqual([
    [false, "true"],
    [true, null],
    [false, "true"],
    [false, "true"],
  ]);
});

/** player/shell#Recording beside a final answer */
test("a recording beside a final answer can still be played, and the options cannot", async () => {
  const { item, component, inputs, notice, confirmation } = await placeFinal(
    "interacting",
    LISTENING,
  );
  inputs()[1]?.click();
  await item.updateComplete;
  confirmation()?.click();
  await item.updateComplete;
  const media = bodyRoot(item).querySelector("provatia-media-interaction");
  expect([notice(), component.readOnly, media?.readOnly]).toEqual([
    "Your answer is final.",
    true,
    false,
  ]);
});

/** player/shell#Final answer after a reload */
test("an open item beside a recording whose option is held shows its answer final", async () => {
  const { item, component, inputs, notice, confirmation } = await placeFinal(
    "interacting",
    LISTENING,
  );
  item.responses = { RESPONSE: { base: { identifier: "B" } } } as never;
  item.answered = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(notice()).toBe("Your answer is final.");
  expect(confirmation()).toBeNull();
  expect(
    inputs().map((input) => [
      input.checked,
      input.getAttribute("aria-disabled"),
    ]),
  ).toEqual([
    [false, "true"],
    [true, null],
    [false, "true"],
    [false, "true"],
  ]);
});

/** player/shell#Default beside a recording */
test("the default its author gave an open item is no final answer until the candidate confirms it", async () => {
  const { item, component, given, inputs, confirmation } = await placeFinal(
    "interacting",
    LISTENING,
  );
  item.responses = { RESPONSE: { base: { identifier: "B" } } } as never;
  await item.updateComplete;
  await component.updateComplete;
  expect(inputs()[1]?.checked).toBe(true);
  expect(component.readOnly).toBe(false);
  inputs()[1]?.click();
  await item.updateComplete;
  confirmation()?.click();
  expect(given).toEqual([{ base: { identifier: "B" } }]);
});

/** player/accessibility#Question after an answer confirmed by the keyboard */
test("once an answer is confirmed by the keyboard, Tab enters the next question", async () => {
  const { item, inputs, confirmation } = await placeFinal();
  const before = document.createElement("button");
  item.before(before);
  onTestFinished(() => before.remove());
  inputs()[0]?.focus();
  await userEvent.keyboard("{ArrowDown}");
  confirmation()?.focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(() => item.shadowRoot?.activeElement?.getAttribute("role"))
    .toBe("status");
  item.answered = false;
  item.responses = {};
  item.markup = itemMarkup(
    OPTIONS.replace("red", "blue"),
    RESPONSE_DECLARATION,
  );
  await item.updateComplete;
  before.focus();
  await userEvent.tab();
  const next = bodyRoot(item).querySelector("provatia-choice-interaction");
  expect(next?.shadowRoot?.activeElement?.localName).toBe("input");
});

/**
 * player/rendering#Option not confirmed as the question closes
 * player/rendering#Confirmation that goes
 */
test("a question closed without an answer, as by its time, shows no option chosen, and does not say that an answer is final", async () => {
  const { item, component, given, inputs, notice, confirmation } =
    await placeFinal();
  inputs()[1]?.click();
  await item.updateComplete;
  confirmation()?.focus();
  item.status = "closed";
  await item.updateComplete;
  await component.updateComplete;
  expect(notice()).toBeUndefined();
  await expect.poll(() => document.activeElement).toBe(item);
  expect(inputs().map((input) => input.checked)).toEqual(Array(4).fill(false));
  expect(given).toEqual([]);
});

/** player/rendering#Focus on a control that goes */
test("as the attempt is suspended, the confirmation leaves the focus to the words beside it", async () => {
  const { item, inputs, confirmation } = await placeFinal();
  inputs()[1]?.click();
  await item.updateComplete;
  confirmation()?.focus();
  item.readOnly = true;
  await item.updateComplete;
  expect(confirmation()).toBeNull();
  await expect
    .poll(() => item.shadowRoot?.activeElement?.getAttribute("role"))
    .toBe("status");
});

/** player/shell#Final answer after a reload */
test("the other options of an answer that becomes final while the attempt is suspended are unavailable", async () => {
  const { item, component, inputs } = await placeFinal();
  item.readOnly = true;
  item.responses = { RESPONSE: { base: { identifier: "B" } } } as never;
  await item.updateComplete;
  await component.updateComplete;
  item.answered = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(inputs().map((input) => input.getAttribute("aria-disabled"))).toEqual([
    "true",
    null,
    "true",
    "true",
  ]);
});

/** A picture, described where `alt` is given. */
const picture = (alt = "") =>
  `<img src="/v1/assets/grant/root/mars.png" alt="${alt}"/>`;

/** player/shell#Choice confirmed by the keyboard */
test.each([
  ["its picture's description", picture("A red planet"), "“A red planet”"],
  ["its place, where nothing describes its picture", picture(), "option 2"],
])("the confirmation names an option by %s", async (_, content, named) => {
  const { item, inputs, confirmation } = await placeFinal(
    "interacting",
    QUESTION.replace(">B<", `>${content}<`),
  );
  inputs()[1]?.click();
  await item.updateComplete;
  expect(confirmation()?.textContent.trim()).toBe(
    `Confirm ${named} as your final answer`,
  );
});

/** player/shell#Choice confirmed by the keyboard */
test("the one option of a response that could hold several is given once confirmed", async () => {
  const { item, given, inputs, confirmation } = await placeFinal(
    "interacting",
    QUESTION.replace('cardinality="single"', 'cardinality="multiple"'),
  );
  inputs()[1]?.click();
  await item.updateComplete;
  confirmation()?.click();
  expect(given).toEqual([{ list: { identifier: ["B"] } }]);
});

test("the words of a final answer follow the locale of the item", async () => {
  const { item, inputs, notice, confirmation } = await placeFinal();
  inputs()[1]?.click();
  item.locale = INDONESIAN;
  await expect
    .poll(notice)
    .toBe(
      "Jawaban pertama yang Anda konfirmasi bersifat final: pilih satu opsi, lalu konfirmasikan.",
    );
  expect(confirmation()?.textContent.trim()).toBe(
    "Konfirmasi “B” sebagai jawaban final",
  );
  expect(confirmation()?.closest("[lang]")?.getAttribute("lang")).toBe("id");
});

/** player/shell#Suspended before the confirmation */
test("an option chosen before a suspension is offered for confirmation only once the item takes answers again", async () => {
  const { item, given, inputs, confirmation } = await placeFinal();
  inputs()[1]?.click();
  await item.updateComplete;
  item.readOnly = true;
  await item.updateComplete;
  expect(confirmation()).toBeNull();
  item.readOnly = false;
  await item.updateComplete;
  confirmation()?.click();
  expect(given).toEqual([{ base: { identifier: "B" } }]);
});
