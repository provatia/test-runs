import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { type InteractionArguments, showInteraction } from "./support.ts";

/** What a story of the order interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** The choices of three inner planets. */
const PLANETS = `<qti-simple-choice identifier="A">Earth</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice><qti-simple-choice identifier="C">Venus</qti-simple-choice>`;

/** An item renderer showing one order interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-order-interaction",
    story.body,
    ["ordered", "identifier"],
    "[data-move]",
    story,
  );
}

/**
 * `<provatia-order-interaction>` shows a `qti-order-interaction` inside the
 * item renderer: the candidate arranges its choices, dragging each by its
 * handle, or moving it with its controls. With `min-choices`, the candidate
 * adds the choices to arrange, up to `max-choices`, from a second list. The
 * response is NULL until the first move.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Order interaction",
  component: "provatia-order-interaction",
  render,
  args: {
    body: `<qti-order-interaction response-identifier="RESPONSE"><qti-prompt>Arrange the planets by their distance from the Sun, nearest first.</qti-prompt>${PLANETS}</qti-order-interaction>`,
  },
};

export default META;

/** The choices in the order presented, before the candidate moves any. */
export const Default: Story = {};

/** The first control has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** The choices in the order the candidate recorded. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { list: { identifier: ["C", "A", "B"] } } } },
};

/**
 * Two choices are in an order that allows two, so the third cannot be
 * added.
 */
export const Disabled: Story = {
  args: {
    body: `<qti-order-interaction response-identifier="RESPONSE" min-choices="2" max-choices="2"><qti-prompt>Choose the two planets nearest the Sun, nearest first.</qti-prompt>${PLANETS}</qti-order-interaction>`,
    responses: { RESPONSE: { list: { identifier: ["C", "A"] } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-order-interaction response-identifier="RESPONSE"><qti-prompt>رتّب الكواكب حسب بعدها عن الشمس.</qti-prompt><qti-simple-choice identifier="A">الأرض</qti-simple-choice><qti-simple-choice identifier="B">المريخ</qti-simple-choice><qti-simple-choice identifier="C">الزهرة</qti-simple-choice></qti-order-interaction></div>`,
  },
};

/**
 * Of the classes `qti-labels-upper-alpha` and
 * `qti-labels-suffix-parenthesis`, the places of the order are lettered;
 * of `qti-choices-top`, the choices not in it stand above it.
 */
export const Labeled: Story = {
  args: {
    body: `<qti-order-interaction class="qti-labels-upper-alpha qti-labels-suffix-parenthesis qti-choices-top" response-identifier="RESPONSE" min-choices="1" max-choices="3"><qti-prompt>Choose the planets nearest the Sun, nearest first.</qti-prompt>${PLANETS}</qti-order-interaction>`,
    responses: { RESPONSE: { list: { identifier: ["C", "A"] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares a message for, which shows beneath it.
 */
export const Invalid: Story = {
  args: {
    body: `<qti-order-interaction response-identifier="RESPONSE" min-choices="2" max-choices="2" data-min-selections-message="Order two planets"><qti-prompt>Choose the two planets nearest the Sun, nearest first.</qti-prompt>${PLANETS}</qti-order-interaction>`,
    responses: { RESPONSE: { list: { identifier: ["C"] } } },
    brokenConstraints: { RESPONSE: ["min_choices"] },
  },
};

/**
 * Of the class `qti-orientation-horizontal`, the choices stand side by side,
 * and are moved to the sides.
 */
export const Horizontal: Story = {
  args: {
    body: `<qti-order-interaction class="qti-orientation-horizontal" response-identifier="RESPONSE"><qti-prompt>Arrange the planets by their distance from the Sun, nearest first.</qti-prompt>${PLANETS}</qti-order-interaction>`,
  },
};

/** On a phone they have no room side by side, and are moved up and down. */
export const HorizontalNarrow: Story = { args: Horizontal.args ?? {} };

/** Right to left, the first stands at the right, and moves to the left. */
export const HorizontalRightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-order-interaction class="qti-orientation-horizontal" response-identifier="RESPONSE"><qti-prompt>رتّب الكواكب حسب بعدها عن الشمس.</qti-prompt><qti-simple-choice identifier="A">الأرض</qti-simple-choice><qti-simple-choice identifier="B">المريخ</qti-simple-choice><qti-simple-choice identifier="C">الزهرة</qti-simple-choice></qti-order-interaction></div>`,
  },
};
