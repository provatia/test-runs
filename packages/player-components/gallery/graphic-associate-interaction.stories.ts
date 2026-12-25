import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the graphic associate interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /** `max-associations`. */
  readonly maxAssociations: number;
}

type Story = StoryObj<Arguments>;

/**
 * An item renderer showing one graphic associate interaction over the
 * planets.
 */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-graphic-associate-interaction",
    `<qti-graphic-associate-interaction response-identifier="RESPONSE" min-associations="1" max-associations="${String(story.maxAssociations)}"><qti-prompt>${story.prompt}</qti-prompt><img src="images/planets.svg" alt="Three planets in a row" width="400" height="200"/><qti-associable-hotspot identifier="H1" shape="circle" coords="80,100,40" hotspot-label="Mercury" match-max="2"/><qti-associable-hotspot identifier="H2" shape="circle" coords="200,100,40" hotspot-label="Earth" match-max="2"/><qti-associable-hotspot identifier="H3" shape="circle" coords="320,100,40" hotspot-label="Mars" match-max="2"/></qti-graphic-associate-interaction>`,
    ["multiple", "pair"],
    ".hotspot",
    story,
  );
}

/**
 * `<provatia-graphic-associate-interaction>` shows a
 * `qti-graphic-associate-interaction` inside the item renderer: the
 * candidate pairs areas of an image by pressing one and then another; each
 * pair is drawn as a line between the two and listed beneath the image with
 * a control that undoes it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Graphic associate interaction",
  component: "provatia-graphic-associate-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the pairs drawn and listed, as the Selected story does.",
    },
  },
  args: {
    prompt: "Connect the planets that have fewer than three moons each.",
    maxAssociations: 3,
  },
};

export default META;

/** No pair is made. */
export const Default: Story = {};

/** The first hotspot has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** Two pairs are made. */
export const Selected: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          pair: [
            ["H1", "H2"],
            ["H2", "H3"],
          ],
        },
      },
    },
  },
};

/** The one pair allowed is made, so no hotspot can be pressed. */
export const Disabled: Story = {
  args: {
    maxAssociations: 1,
    responses: { RESPONSE: { list: { pair: [["H1", "H3"]] } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "صِل بين الكواكب التي لها أقل من ثلاثة أقمار.",
    rightToLeft: true,
    responses: { RESPONSE: { list: { pair: [["H1", "H2"]] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_associations"] } },
};
