import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the hotspot interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /** The cardinality of the response and `max-choices`. */
  readonly cardinality: "single" | "multiple";
  readonly maxChoices: number;
  /** The classes of the interaction, of the QTI shared vocabulary. */
  readonly classes: string;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one hotspot interaction over the planets. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-hotspot-interaction",
    `<qti-hotspot-interaction class="${story.classes}" response-identifier="RESPONSE" min-choices="1" max-choices="${String(story.maxChoices)}"><qti-prompt>${story.prompt}</qti-prompt><img src="images/planets.svg" alt="Three planets in a row" width="400" height="200"/><qti-hotspot-choice identifier="H1" shape="circle" coords="80,100,40" hotspot-label="Mercury"/><qti-hotspot-choice identifier="H2" shape="circle" coords="200,100,40" hotspot-label="Earth"/><qti-hotspot-choice identifier="H3" shape="circle" coords="320,100,40" hotspot-label="Mars"/></qti-hotspot-interaction>`,
    [story.cardinality, "identifier"],
    ".hotspot",
    story,
  );
}

/**
 * `<provatia-hotspot-interaction>` shows a `qti-hotspot-interaction` inside
 * the item renderer: areas of an image, each drawn in its shape and named
 * by its label, of which the candidate selects one, or up to `max-choices`
 * when the response holds several.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Hotspot interaction",
  component: "provatia-hotspot-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the hotspots selected, as the Selected story does.",
    },
  },
  args: {
    prompt: "Select Mars.",
    cardinality: "single",
    maxChoices: 1,
    classes: "",
  },
};

export default META;

/** No hotspot is selected. */
export const Default: Story = {};

/** The first hotspot has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** One hotspot is selected. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { base: { identifier: "H3" } } } },
};

/** One hotspot of the one allowed is selected, so the others cannot be. */
export const Disabled: Story = {
  args: {
    prompt: "Select the planet nearest the Sun.",
    cardinality: "multiple",
    maxChoices: 1,
    responses: { RESPONSE: { list: { identifier: ["H1"] } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "اختر المريخ.",
    rightToLeft: true,
    responses: { RESPONSE: { base: { identifier: "H3" } } },
  },
};

/**
 * In an interaction of the class `qti-unselected-hidden`, only the hotspot
 * selected, Mars, is drawn.
 */
export const UnselectedHidden: Story = {
  args: {
    classes: "qti-unselected-hidden",
    responses: { RESPONSE: { base: { identifier: "H3" } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_choices"] } },
};
