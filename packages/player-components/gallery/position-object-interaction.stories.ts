import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the position object interaction shows. */
interface Arguments extends InteractionArguments {
  /** The text before the stage. */
  readonly instruction: string;
}

type Story = StoryObj<Arguments>;

/**
 * An item renderer showing one position object interaction: a rover to be
 * placed on a map.
 */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-position-object-interaction",
    `<p>${story.instruction}</p><qti-position-object-stage><img src="images/crater-map.svg" alt="A map of a region of Mars with two craters and a valley" width="400" height="300"/><qti-position-object-interaction response-identifier="RESPONSE" min-choices="1" max-choices="1"><img src="images/rover.svg" alt="A rover" width="40" height="40"/></qti-position-object-interaction></qti-position-object-stage>`,
    ["single", "point"],
    ".surface",
    story,
  );
}

/**
 * `<provatia-position-object-interaction>` shows a
 * `qti-position-object-interaction` inside the item renderer, over the
 * image of its stage: the candidate drags the object onto the stage, taps
 * the stage where it goes, or moves the cursor with the arrow keys and
 * presses Enter; the place is listed with a control that removes it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Position object interaction",
  component: "provatia-position-object-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "The stage shows the object placed, as the Placed story does, and no selection.",
      disabled:
        "The stage stays a control once max-choices are placed, so that the object can be placed elsewhere.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the object placed, as the Placed story does.",
    },
  },
  args: {
    instruction: "Place the rover beside the larger crater.",
  },
};

export default META;

/** The object is not placed. */
export const Default: Story = {};

/** The stage has the focus, which shows the cursor at its centre. */
export const Focused: Story = { args: { focused: true } };

/** The object is placed, and the place listed. */
export const Placed: Story = {
  args: { responses: { RESPONSE: { base: { point: [240, 220] } } } },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    instruction: "ضع المركبة بجانب الفوهة الأكبر.",
    rightToLeft: true,
    responses: { RESPONSE: { base: { point: [240, 220] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_choices"] } },
};
