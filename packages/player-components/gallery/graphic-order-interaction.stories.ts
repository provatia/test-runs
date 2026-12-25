import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the graphic order interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /** `max-choices`, when the interaction declares it. */
  readonly maxChoices: number | undefined;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one graphic order interaction over the planets. */
function render(story: Arguments): HTMLElement {
  const most =
    story.maxChoices === undefined
      ? ""
      : ` max-choices="${String(story.maxChoices)}"`;
  return showInteraction(
    "provatia-graphic-order-interaction",
    `<qti-graphic-order-interaction response-identifier="RESPONSE" min-choices="1"${most}><qti-prompt>${story.prompt}</qti-prompt><img src="images/planets.svg" alt="Three planets in a row" width="400" height="200"/><qti-hotspot-choice identifier="H1" shape="circle" coords="80,100,40" hotspot-label="Mercury"/><qti-hotspot-choice identifier="H2" shape="circle" coords="200,100,40" hotspot-label="Earth"/><qti-hotspot-choice identifier="H3" shape="circle" coords="320,100,40" hotspot-label="Mars"/></qti-graphic-order-interaction>`,
    ["ordered", "identifier"],
    ".hotspot",
    story,
  );
}

/**
 * `<provatia-graphic-order-interaction>` shows a
 * `qti-graphic-order-interaction` inside the item renderer: the candidate
 * orders areas of an image by pressing them in turn, each drawn with its
 * place, and takes one out of the order by pressing it again; the order is
 * listed beneath the image.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Graphic order interaction",
  component: "provatia-graphic-order-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the hotspots ordered, as the Selected story does.",
    },
  },
  args: {
    prompt: "Order the planets from the largest to the smallest.",
    maxChoices: undefined,
  },
};

export default META;

/** No hotspot is ordered. */
export const Default: Story = {};

/** The first hotspot has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** Two hotspots are ordered. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { list: { identifier: ["H2", "H3"] } } } },
};

/** The one hotspot allowed is ordered, so the others cannot be. */
export const Disabled: Story = {
  args: {
    prompt: "Select the largest planet.",
    maxChoices: 1,
    responses: { RESPONSE: { list: { identifier: ["H2"] } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "رتّب الكواكب من الأكبر إلى الأصغر.",
    rightToLeft: true,
    responses: { RESPONSE: { list: { identifier: ["H2", "H3"] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_choices"] } },
};
