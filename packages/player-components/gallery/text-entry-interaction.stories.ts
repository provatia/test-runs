import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the text entry interaction shows. */
interface Arguments extends InteractionArguments {
  /** The item body holding the interaction. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one text entry interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-text-entry-interaction",
    story.body,
    ["single", "string"],
    "input",
    story,
  );
}

/**
 * `<provatia-text-entry-interaction>` shows a `qti-text-entry-interaction`
 * inside the item renderer: a field in the running text, sized for its
 * `expected-length`, into which the candidate types. A number typed for a
 * numeric response is read in the base the interaction declares, and the
 * text as typed is also reported for the response its `string-identifier`
 * names. With `data-length-hint="dashes"`, it shows a dash for each expected
 * character that is not typed yet.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Text entry interaction",
  component: "provatia-text-entry-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "The field holds the text typed, as the Answered story shows, and no selection.",
      disabled: "Nothing disables the field: the candidate may always type.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response in the field, as the Answered story does.",
    },
  },
  args: {
    body: `<p>The highest volcano on Mars is <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="12"/>.</p>`,
  },
};

export default META;

/** The field is empty. */
export const Default: Story = {};

/** The field has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** The field shows the response recorded. */
export const Answered: Story = {
  args: { responses: { RESPONSE: { base: { string: "Olympus Mons" } } } },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><p>أعلى بركان على المريخ هو <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="12"/>.</p></div>`,
    responses: { RESPONSE: { base: { string: "أوليمبوس مونس" } } },
  },
};

/**
 * Fields of the classes `qti-input-width-1`, `-4`, `-10`, and `-72`, each
 * at least as wide as its characters, and as the container at most.
 */
export const Widths: Story = {
  args: {
    body: [1, 4, 10, 72]
      .map(
        (width) =>
          `<p>${String(width)}: <qti-text-entry-interaction class="qti-input-width-${String(width)}" response-identifier="WIDTH_${String(width)}"/></p>`,
      )
      .join(""),
  },
};

/**
 * With `data-length-hint="dashes"`, a word whose last letters are missing: a
 * dash stands for each character that is not typed yet.
 */
export const Dashes: Story = {
  args: {
    body: [
      ["In spring the tree blo", "NONE", 5],
      ["Its petals fall in the wi", "SOME", 2],
      ["Then its fruit ri", "ALL", 4],
    ]
      .map(
        ([before, response, letters]) =>
          `<p>${String(before)}<qti-text-entry-interaction response-identifier="${String(response)}" expected-length="${String(letters)}" data-length-hint="dashes"/>.</p>`,
      )
      .join(""),
    responses: {
      SOME: { base: { string: "n" } },
      ALL: { base: { string: "pens" } },
    },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares a message for, which shows beneath it.
 */
export const Invalid: Story = {
  args: {
    body: `<p>The highest volcano on Mars is <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="12" pattern-mask="[A-Z][a-z]+ [A-Z][a-z]+" data-patternmask-message="Write two words, each with a capital"/>.</p>`,
    responses: { RESPONSE: { base: { string: "olympus mons" } } },
    brokenConstraints: { RESPONSE: ["pattern_mask"] },
  },
};
