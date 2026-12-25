import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the graphic gap match interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /** `max-associations`. */
  readonly maxAssociations: number;
  /** The classes of the interaction, of the QTI shared vocabulary. */
  readonly classes: string;
}

type Story = StoryObj<Arguments>;

/**
 * An item renderer showing one graphic gap match interaction: an image of
 * a ringed planet, to be placed on Earth, and the name of Mars, to be
 * placed on Mars.
 */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-graphic-gap-match-interaction",
    `<qti-graphic-gap-match-interaction class="${story.classes}" response-identifier="RESPONSE" min-associations="1" max-associations="${String(story.maxAssociations)}"><qti-prompt>${story.prompt}</qti-prompt><img src="images/planets.svg" alt="Three planets in a row" width="400" height="200"/><qti-gap-img identifier="IMG1" match-max="1"><img src="images/ringed-planet.svg" alt="A planet with rings" width="60" height="40"/></qti-gap-img><qti-gap-text identifier="TXT1" match-max="1">Mars</qti-gap-text><qti-associable-hotspot identifier="H1" shape="circle" coords="80,100,40" hotspot-label="Mercury" match-max="1"/><qti-associable-hotspot identifier="H2" shape="circle" coords="200,100,40" hotspot-label="Earth" match-max="1"/><qti-associable-hotspot identifier="H3" shape="circle" coords="320,100,40" hotspot-label="Mars" match-max="1"/></qti-graphic-gap-match-interaction>`,
    ["multiple", "directedPair"],
    ".provatia-pick",
    story,
  );
}

/**
 * `<provatia-graphic-gap-match-interaction>` shows a
 * `qti-graphic-gap-match-interaction` inside the item renderer: the
 * candidate places its choices on areas of an image, by dragging a choice
 * onto a hotspot, or by pressing a choice and then the hotspot; a hotspot
 * shows the choices it holds, and pressing it with no choice picked
 * empties it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Graphic gap match interaction",
  component: "provatia-graphic-gap-match-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the choices on the hotspots, as the Selected story does.",
    },
  },
  args: {
    prompt: "Mark Earth with the ringed planet, and Mars with its name.",
    maxAssociations: 2,
    classes: "",
  },
};

export default META;

/** No choice is placed. */
export const Default: Story = {};

/** The first choice has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** Both choices are placed, each shown on its hotspot. */
export const Selected: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          directedPair: [
            ["IMG1", "H2"],
            ["TXT1", "H3"],
          ],
        },
      },
    },
  },
};

/** The one association allowed is made, so no choice can be picked. */
export const Disabled: Story = {
  args: {
    maxAssociations: 1,
    responses: { RESPONSE: { list: { directedPair: [["IMG1", "H1"]] } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "ضع الكوكب ذا الحلقات على الأرض، واسم المريخ على المريخ.",
    rightToLeft: true,
    responses: { RESPONSE: { list: { directedPair: [["IMG1", "H2"]] } } },
  },
};

/**
 * Of the class `qti-choices-left`, the choices stand left of the image, and
 * above it where the two do not fit; of `qti-unselected-hidden`, a hotspot
 * is drawn only while a choice is picked.
 */
export const ChoicesLeft: Story = {
  args: { classes: "qti-choices-left qti-unselected-hidden" },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_associations"] } },
};
