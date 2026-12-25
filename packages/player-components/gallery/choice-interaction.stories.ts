import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** The prompt and choices of a single-choice question. */
const PLANET = `
  <qti-prompt>Which planet is known as the red planet?</qti-prompt>
  <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
  <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
  <qti-simple-choice identifier="ChoiceC">Jupiter</qti-simple-choice>`;

/** The prompt and choices of a question with two correct choices. */
const GIANTS = `
  <qti-prompt>Which two of these planets are gas giants?</qti-prompt>
  <qti-simple-choice identifier="ChoiceA">Jupiter</qti-simple-choice>
  <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
  <qti-simple-choice identifier="ChoiceC">Saturn</qti-simple-choice>
  <qti-simple-choice identifier="ChoiceD">Venus</qti-simple-choice>`;

/** The prompt and choices of a question of six elements. */
const ELEMENTS = `
  <qti-prompt>Which of these elements are gases at room temperature?</qti-prompt>
  <qti-simple-choice identifier="H">Hydrogen</qti-simple-choice><qti-simple-choice identifier="He">Helium</qti-simple-choice><qti-simple-choice identifier="C">Carbon</qti-simple-choice><qti-simple-choice identifier="O">Oxygen</qti-simple-choice><qti-simple-choice identifier="N">Nitrogen</qti-simple-choice><qti-simple-choice identifier="Cl">Chlorine</qti-simple-choice>`;

/** What a story of the choice interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
  /** The cardinality of the response. */
  readonly cardinality: "single" | "multiple";
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one choice interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-choice-interaction",
    story.body,
    [story.cardinality, "identifier"],
    "input",
    story,
  );
}

/**
 * `<provatia-choice-interaction>` shows a `qti-choice-interaction` inside
 * the item renderer. The candidate selects one of its choices or, when the
 * interaction is bound to a response of multiple cardinality, up to
 * `max-choices` of them; once that many are selected, the others cannot
 * be.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Choice interaction",
  component: "provatia-choice-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as selected choices, as the Selected story does.",
    },
  },
  args: {
    body: `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">${PLANET}</qti-choice-interaction>`,
    cardinality: "single",
  },
};

export default META;

/** No choice is selected. */
export const Default: Story = {};

/**
 * The first choice has the focus, as after the candidate moves to it with
 * the keyboard.
 */
export const Focused: Story = { args: { focused: true } };

/** One choice is selected. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { base: { identifier: "ChoiceB" } } } },
};

/**
 * Two choices are selected of an interaction that allows two, so the
 * others cannot be selected.
 */
export const Disabled: Story = {
  args: {
    body: `<qti-choice-interaction response-identifier="RESPONSE" max-choices="2">${GIANTS}</qti-choice-interaction>`,
    cardinality: "multiple",
    responses: { RESPONSE: { list: { identifier: ["ChoiceA", "ChoiceC"] } } },
  },
};

/**
 * The item body is in Arabic, written right to left in the Arabic font
 * family of the tokens.
 */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>أي هذه الكواكب يُعرف بالكوكب الأحمر؟</qti-prompt><qti-simple-choice identifier="ChoiceA">الزهرة</qti-simple-choice><qti-simple-choice identifier="ChoiceB">المريخ</qti-simple-choice><qti-simple-choice identifier="ChoiceC">المشتري</qti-simple-choice></qti-choice-interaction></div>`,
    responses: { RESPONSE: { base: { identifier: "ChoiceB" } } },
  },
};

/**
 * The item body is in Japanese, in the Japanese font family of the tokens,
 * with the reading of a kanji above it.
 */
export const Japanese: Story = {
  args: {
    body: `<div lang="ja"><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>だんだん 日本の しゅうかんに きました。<ruby>慣<rt>な</rt></ruby>れる の いみは どれですか。</qti-prompt><qti-simple-choice identifier="ChoiceA">なれる</qti-simple-choice><qti-simple-choice identifier="ChoiceB">わすれる</qti-simple-choice><qti-simple-choice identifier="ChoiceC">おぼえる</qti-simple-choice></qti-choice-interaction></div>`,
    responses: { RESPONSE: { base: { identifier: "ChoiceA" } } },
  },
};

/** The item body is in Korean, in the Korean font family of the tokens. */
export const Korean: Story = {
  args: {
    body: `<div lang="ko"><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>다음 그림을 보고 알맞은 것을 고르십시오.</qti-prompt><qti-simple-choice identifier="ChoiceA">사과</qti-simple-choice><qti-simple-choice identifier="ChoiceB">우유</qti-simple-choice><qti-simple-choice identifier="ChoiceC">시계</qti-simple-choice></qti-choice-interaction></div>`,
  },
};

/**
 * Of the class `qti-choices-stacking-3`, the choices stand in three
 * columns, read row by row.
 */
export const Stacked: Story = {
  args: {
    body: `<qti-choice-interaction class="qti-choices-stacking-3" response-identifier="RESPONSE" max-choices="0">${ELEMENTS}</qti-choice-interaction>`,
    cardinality: "multiple",
  },
};

/**
 * Of the classes `qti-choices-stacking-2` and `qti-orientation-vertical`,
 * the choices stand in two columns, read column by column.
 */
export const StackedVertically: Story = {
  args: {
    body: `<qti-choice-interaction class="qti-choices-stacking-2 qti-orientation-vertical" response-identifier="RESPONSE" max-choices="0">${ELEMENTS}</qti-choice-interaction>`,
    cardinality: "multiple",
  },
};

/**
 * Of the class `qti-orientation-horizontal`, the three choices stand in a
 * row.
 */
export const Horizontal: Story = {
  args: {
    body: `<qti-choice-interaction class="qti-orientation-horizontal" response-identifier="RESPONSE" max-choices="1">${PLANET}</qti-choice-interaction>`,
  },
};

/**
 * Of the classes `qti-labels-upper-alpha` and
 * `qti-labels-suffix-parenthesis`, the choices are lettered A), B), C).
 */
export const Labeled: Story = {
  args: {
    body: `<qti-choice-interaction class="qti-labels-upper-alpha qti-labels-suffix-parenthesis" response-identifier="RESPONSE" max-choices="1">${PLANET}</qti-choice-interaction>`,
  },
};

/**
 * Of the classes `qti-input-control-hidden` and `qti-labels-decimal`, the
 * choices show no radio button, and the one selected shows it by its
 * border and background.
 */
export const WithoutControls: Story = {
  args: {
    body: `<qti-choice-interaction class="qti-input-control-hidden qti-labels-decimal" response-identifier="RESPONSE" max-choices="1">${PLANET}</qti-choice-interaction>`,
    responses: { RESPONSE: { base: { identifier: "ChoiceB" } } },
  },
};

/**
 * Of the class `qti-writing-orientation-vertical-rl`, the interaction is
 * written in vertical lines that follow one another from right to left.
 */
export const VerticalWriting: Story = {
  args: {
    body: `<qti-choice-interaction class="qti-writing-orientation-vertical-rl" response-identifier="RESPONSE" max-choices="1">${PLANET}</qti-choice-interaction>`,
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares a message for, which shows beneath it.
 */
export const Invalid: Story = {
  args: {
    body: `<qti-choice-interaction response-identifier="RESPONSE" min-choices="2" max-choices="2" data-min-selections-message="Choose two answers">${GIANTS}</qti-choice-interaction>`,
    cardinality: "multiple",
    responses: { RESPONSE: { list: { identifier: ["ChoiceA"] } } },
    brokenConstraints: { RESPONSE: ["min_choices"] },
  },
};
