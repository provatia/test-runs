import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { type InteractionArguments, showInteraction } from "./support.ts";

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

/**
 * Two hotspots are selected of an interaction that allows two, so the other
 * cannot be selected.
 */
export const Disabled: Story = {
  args: {
    prompt: "Select the two planets nearest the Sun.",
    cardinality: "multiple",
    maxChoices: 2,
    responses: { RESPONSE: { list: { identifier: ["H1", "H2"] } } },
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
