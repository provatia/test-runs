import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the select point interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one select point interaction over the map. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-select-point-interaction",
    `<qti-select-point-interaction response-identifier="RESPONSE" min-choices="1" max-choices="2"><qti-prompt>${story.prompt}</qti-prompt><img src="images/crater-map.svg" alt="A map of a region of Mars with two craters and a valley" width="400" height="300"/></qti-select-point-interaction>`,
    ["multiple", "point"],
    ".surface",
    story,
  );
}

/**
 * `<provatia-select-point-interaction>` shows a
 * `qti-select-point-interaction` inside the item renderer: the candidate
 * marks points of an image by clicking or tapping it, or with the keyboard
 * by moving a cursor with the arrow keys and pressing Enter, up to
 * `max-choices`; each point is listed with a control that removes it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Select point interaction",
  component: "provatia-select-point-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "The image shows the points marked, as the Marked story does, and no selection.",
      disabled:
        "The image stays a control once max-choices are marked, so that a point can be removed at the cursor.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the points marked, as the Marked story does.",
    },
  },
  args: {
    prompt: "Mark the two craters on the map.",
  },
};

export default META;

/** No point is marked. */
export const Default: Story = {};

/** The image has the focus, which shows the cursor at its centre. */
export const Focused: Story = { args: { focused: true } };

/** Two points are marked, each listed with its control. */
export const Marked: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          point: [
            [80, 70],
            [300, 200],
          ],
        },
      },
    },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "حدّد الفوهتين على الخريطة.",
    rightToLeft: true,
    responses: { RESPONSE: { list: { point: [[80, 70]] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_choices"] } },
};
