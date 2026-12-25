import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the inline choice interaction shows. */
interface Arguments extends InteractionArguments {
  /** The item body holding the interaction. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** An inline choice of the moons of Mars. */
const MOONS = `<qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="One">one moon</qti-inline-choice><qti-inline-choice identifier="Two">two moons</qti-inline-choice><qti-inline-choice identifier="None">no moon</qti-inline-choice></qti-inline-choice-interaction>`;

/** An item renderer showing one inline choice interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-inline-choice-interaction",
    story.body,
    ["single", "identifier"],
    "select",
    story,
  );
}

/**
 * `<provatia-inline-choice-interaction>` shows a
 * `qti-inline-choice-interaction` inside the item renderer: a list of
 * choices in the running text, of which the candidate picks one. Its first
 * option stands for no choice and shows the interaction's `data-prompt`,
 * or the locale's `answer.choose`.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Inline choice interaction",
  component: "provatia-inline-choice-interaction",
  render,
  parameters: {
    absentStates: {
      disabled: "Nothing disables the list: the candidate may always pick.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the option picked, as the Selected story does.",
    },
  },
  args: {
    body: `<p>Mars has ${MOONS}, both small and irregular.</p>`,
  },
};

export default META;

/** No option is picked. */
export const Default: Story = {};

/** The list has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** An option is picked. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { base: { identifier: "Two" } } } },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><p>للمريخ <qti-inline-choice-interaction response-identifier="RESPONSE" data-prompt="اختر"><qti-inline-choice identifier="One">قمر واحد</qti-inline-choice><qti-inline-choice identifier="Two">قمران</qti-inline-choice></qti-inline-choice-interaction>، وكلاهما صغير.</p></div>`,
    responses: { RESPONSE: { base: { identifier: "Two" } } },
  },
};

/**
 * Lists of the classes `qti-input-width-4` and `qti-input-width-20`: the
 * first as wide as its longest choice, the second as twenty characters.
 */
export const Widths: Story = {
  args: {
    body: [4, 20]
      .map(
        (width) =>
          `<p>Mars has ${MOONS.replace(
            "<qti-inline-choice-interaction ",
            `<qti-inline-choice-interaction class="qti-input-width-${String(width)}" `,
          ).replace(
            'response-identifier="RESPONSE"',
            `response-identifier="WIDTH_${String(width)}"`,
          )}.</p>`,
      )
      .join(""),
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares a message for, which shows beneath it.
 */
export const Invalid: Story = {
  args: {
    body: `<p>Mars has ${MOONS.replace(
      "<qti-inline-choice-interaction ",
      '<qti-inline-choice-interaction min-choices="1" data-min-selections-message="Choose how many moons" ',
    )}, both small and irregular.</p>`,
    brokenConstraints: { RESPONSE: ["min_choices"] },
  },
};
