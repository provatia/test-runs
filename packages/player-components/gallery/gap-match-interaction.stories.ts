import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the gap match interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** A sentence of two gaps and three choices to fill them. */
const MOONS = `<qti-gap-match-interaction response-identifier="RESPONSE" min-associations="1" max-associations="2"><qti-prompt>Complete the sentence.</qti-prompt><qti-gap-text identifier="G1" match-max="1">Deimos</qti-gap-text><qti-gap-text identifier="G2" match-max="1">Phobos</qti-gap-text><qti-gap-text identifier="G3" match-max="1">Titan</qti-gap-text><p>Mars has two moons: the larger is <qti-gap identifier="GAP1"/>, and the smaller is <qti-gap identifier="GAP2"/>.</p></qti-gap-match-interaction>`;

/** An item renderer showing one gap match interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-gap-match-interaction",
    story.body,
    ["multiple", "directedPair"],
    ".provatia-pick",
    story,
  );
}

/**
 * `<provatia-gap-match-interaction>` shows a `qti-gap-match-interaction`
 * inside the item renderer: the candidate fills the gaps of its passage
 * with its choices, dragging a choice onto a gap, or, without dragging,
 * pressing a choice and then a gap. A gap shows the choice it holds, and
 * pressing a filled gap empties it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Gap match interaction",
  component: "provatia-gap-match-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response in the gaps, as the Selected story does.",
    },
  },
  args: { body: MOONS, responses: {}, brokenConstraints: {}, focused: false },
};

export default META;

/** Every gap is empty. */
export const Default: Story = {};

/** The first choice has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** One gap holds a choice. */
export const Selected: Story = {
  args: {
    responses: { RESPONSE: { list: { directedPair: [["G2", "GAP1"]] } } },
  },
};

/** Both gaps allowed are filled, so no choice can be placed. */
export const Disabled: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          directedPair: [
            ["G2", "GAP1"],
            ["G1", "GAP2"],
          ],
        },
      },
    },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-gap-match-interaction response-identifier="RESPONSE" max-associations="1"><qti-prompt>أكمل الجملة.</qti-prompt><qti-gap-text identifier="G1" match-max="1">فوبوس</qti-gap-text><qti-gap-text identifier="G2" match-max="1">تيتان</qti-gap-text><p>أكبر أقمار المريخ هو <qti-gap identifier="GAP1"/>.</p></qti-gap-match-interaction></div>`,
    responses: { RESPONSE: { list: { directedPair: [["G1", "GAP1"]] } } },
  },
};

/**
 * Of the class `qti-choices-bottom`, the choices stand below the passage,
 * whose gaps of the classes `qti-input-width-10` and `qti-input-width-1`
 * are ten characters wide and the size of a target.
 */
export const ChoicesBottom: Story = {
  args: {
    body: MOONS.replace(
      "<qti-gap-match-interaction ",
      '<qti-gap-match-interaction class="qti-choices-bottom" ',
    )
      .replace(
        'identifier="GAP1"',
        'identifier="GAP1" class="qti-input-width-10"',
      )
      .replace(
        'identifier="GAP2"',
        'identifier="GAP2" class="qti-input-width-1"',
      ),
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_associations"] } },
};
