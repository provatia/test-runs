import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { ProvatiaItem } from "../src/index.ts";
import {
  bodyOf,
  type InteractionArguments,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the extended text interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
  /** The cardinality of the response. */
  readonly cardinality: "single" | "ordered";
  /** Whether the candidate has hidden the count. */
  readonly countHidden: boolean;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one extended text interaction. */
function render(story: Arguments): HTMLElement {
  const item = showInteraction(
    "provatia-extended-text-interaction",
    story.body,
    [story.cardinality, "string"],
    "textarea",
    story,
  );
  if (story.countHidden && item instanceof ProvatiaItem) {
    onceUpdated(item, () => {
      bodyOf(item)
        ?.querySelector("provatia-extended-text-interaction")
        ?.shadowRoot?.querySelector<HTMLElement>('[part="counter"]')
        ?.click();
    });
  }
  return item;
}

/**
 * `<provatia-extended-text-interaction>` shows a
 * `qti-extended-text-interaction` inside the item renderer: a field of the
 * `expected-lines` it declares, into which the candidate types several
 * paragraphs, or, bound to a container, a field for each string it allows.
 * Of the class `qti-counter-down` or `qti-counter-up`, it counts the
 * characters, or the words, beneath each field, which a press hides.
 * With `data-clipboard="interaction"`, it keeps the answer in its box, with
 * editing controls of its own.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Extended text interaction",
  component: "provatia-extended-text-interaction",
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
      review: "A review shows the response as the ReadOnly story does.",
    },
  },
  args: {
    body: `<qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="4"><qti-prompt>Explain why Mars looks red.</qti-prompt></qti-extended-text-interaction>`,
    cardinality: "single",
    countHidden: false,
  },
};

export default META;

/** The field is empty. */
export const Default: Story = {};

/** The field has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** A response of two paragraphs. */
const ANSWER = {
  RESPONSE: {
    base: {
      string:
        "Its dust holds iron oxide.\n\nThe oxide scatters red light, as rust does.",
    },
  },
};

/** The field shows the response recorded, in two paragraphs. */
export const Answered: Story = { args: { responses: ANSWER } };

/** The response is only read, as by a marker: text of the page. */
export const ReadOnly: Story = {
  args: { ...Answered.args, readOnly: true },
};

/** There is no response to read. */
export const ReadOnlyUnanswered: Story = { args: { readOnly: true } };

/** A field for each of the two strings an ordered response allows. */
export const SeveralStrings: Story = {
  args: {
    body: `<qti-extended-text-interaction response-identifier="RESPONSE" max-strings="2" expected-lines="2"><qti-prompt>Name the two moons of Mars.</qti-prompt></qti-extended-text-interaction>`,
    cardinality: "ordered",
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="4"><qti-prompt>اشرح لماذا يبدو المريخ أحمر.</qti-prompt></qti-extended-text-interaction></div>`,
    responses: {
      RESPONSE: { base: { string: "يحتوي غباره على أكسيد الحديد." } },
    },
  },
};

/** A field of the class `qti-height-lines-3`, three lines tall. */
export const Lines: Story = {
  args: {
    body: `<qti-extended-text-interaction class="qti-height-lines-3" response-identifier="RESPONSE"><qti-prompt>Describe the surface of Mars in a few sentences.</qti-prompt></qti-extended-text-interaction>`,
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares a message for, which shows beneath it.
 */
export const Invalid: Story = {
  args: {
    body: `<qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="2" pattern-mask="[0-9]+" data-patternmask-message="Write a number of days"><qti-prompt>How many Earth days does a year on Mars last?</qti-prompt></qti-extended-text-interaction>`,
    responses: { RESPONSE: { base: { string: "about two years" } } },
    brokenConstraints: { RESPONSE: ["pattern_mask"] },
  },
};

/** The characters left of the expected length are counted down. */
export const CountedDown: Story = {
  args: {
    body: `<qti-extended-text-interaction class="qti-counter-down" expected-length="200" response-identifier="RESPONSE" expected-lines="4"><qti-prompt>Explain why Mars looks red.</qti-prompt></qti-extended-text-interaction>`,
    responses: ANSWER,
  },
};

/** The words typed are counted, as a task of writing asks. */
export const CountedWords: Story = {
  args: {
    body: `<qti-extended-text-interaction class="qti-counter-up" data-counter-unit="words" response-identifier="RESPONSE" expected-lines="4"><qti-prompt>Explain why Mars looks red, in at least 150 words.</qti-prompt></qti-extended-text-interaction>`,
    responses: ANSWER,
  },
};

/** The candidate has hidden the count, which a press shows again. */
export const CountHidden: Story = {
  args: { ...CountedWords.args, countHidden: true },
};

/**
 * The written answer is kept in its box, with its own Cut, Copy, Paste,
 * Undo, and Redo above it; with nothing cut, copied, or changed yet, Paste,
 * Undo, and Redo are unavailable, and so are Cut and Copy until text is
 * selected.
 */
export const KeptInItsBox: Story = {
  args: {
    body: `<qti-extended-text-interaction data-clipboard="interaction" class="qti-counter-up" data-counter-unit="words" response-identifier="RESPONSE" expected-lines="4"><qti-prompt>Write an e-mail to the manager about the meeting.</qti-prompt></qti-extended-text-interaction>`,
    responses: ANSWER,
  },
};
