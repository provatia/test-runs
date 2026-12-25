import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the hottext interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
  /** The cardinality of the response. */
  readonly cardinality: "single" | "multiple";
}

type Story = StoryObj<Arguments>;

/**
 * A passage of three hottexts, of which `maxChoices` may be selected, in an
 * interaction of the classes `classes`.
 */
function passage(maxChoices: number, classes = ""): string {
  return `<qti-hottext-interaction class="${classes}" response-identifier="RESPONSE" max-choices="${String(maxChoices)}"><qti-prompt>Select the words that name bodies in space.</qti-prompt><p>Mars takes 687 days to complete one <qti-hottext identifier="W2">orbit</qti-hottext> of the <qti-hottext identifier="W1">Sun</qti-hottext>, and its two <qti-hottext identifier="W3">moons</qti-hottext> are small.</p></qti-hottext-interaction>`;
}

/** An item renderer showing one hottext interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-hottext-interaction",
    story.body,
    [story.cardinality, "identifier"],
    "[data-choice-identifier]",
    story,
  );
}

/**
 * `<provatia-hottext-interaction>` shows a `qti-hottext-interaction`
 * inside the item renderer: runs of text in a passage, each a hottext the
 * candidate selects, one or, bound to a response of multiple cardinality,
 * up to `max-choices`. The hottexts stay in the running text, where the
 * item's stylesheets reach them, and are radio buttons of a group, or
 * checkboxes.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Hottext interaction",
  component: "provatia-hottext-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as selected hottexts, as the Selected story does.",
    },
  },
  args: {
    body: passage(1),
    cardinality: "single",
  },
};

export default META;

/** No hottext is selected. */
export const Default: Story = {};

/**
 * The first hottext has the focus, as after the candidate moves to it with
 * the keyboard.
 */
export const Focused: Story = { args: { focused: true } };

/** One hottext is selected. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { base: { identifier: "W1" } } } },
};

/**
 * Two hottexts are selected of an interaction that allows two, so the
 * other cannot be selected.
 */
export const Disabled: Story = {
  args: {
    body: passage(2),
    cardinality: "multiple",
    responses: { RESPONSE: { list: { identifier: ["W1", "W3"] } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-hottext-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>اختر الكلمة التي تسمي مسار المريخ.</qti-prompt><p>يحتاج المريخ إلى 687 يومًا ليكمل <qti-hottext identifier="W2">مداره</qti-hottext> حول <qti-hottext identifier="W1">الشمس</qti-hottext>.</p></qti-hottext-interaction></div>`,
    responses: { RESPONSE: { base: { identifier: "W2" } } },
  },
};

/**
 * In an interaction of the class `qti-unselected-hidden`, the hottexts are
 * not marked until selected; "Sun" is selected.
 */
export const UnselectedHidden: Story = {
  args: {
    body: passage(1, "qti-unselected-hidden"),
    responses: { RESPONSE: { base: { identifier: "W1" } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares a message for, which shows beneath it.
 */
export const Invalid: Story = {
  args: {
    body: passage(2).replace(
      "<qti-hottext-interaction ",
      '<qti-hottext-interaction min-choices="2" data-min-selections-message="Select two words" ',
    ),
    cardinality: "multiple",
    responses: { RESPONSE: { list: { identifier: ["W1"] } } },
    brokenConstraints: { RESPONSE: ["min_choices"] },
  },
};
