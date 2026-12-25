import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the match interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** Missions to match with the bodies they explored. */
const MISSIONS = `<qti-match-interaction response-identifier="RESPONSE" min-associations="1" max-associations="2"><qti-prompt>Match each mission with the body it explored.</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="1">Mariner 4</qti-simple-associable-choice><qti-simple-associable-choice identifier="L" match-max="1">Luna 2</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="R1" match-max="1">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="R2" match-max="1">The Moon</qti-simple-associable-choice><qti-simple-associable-choice identifier="R3" match-max="1">Venus</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>`;

/** An item renderer showing one match interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-match-interaction",
    story.body,
    ["multiple", "directedPair"],
    ".provatia-pick",
    story,
  );
}

/**
 * `<provatia-match-interaction>` shows a `qti-match-interaction` inside the
 * item renderer: each choice of its first set is a row holding a control
 * for each choice of its second, which the candidate presses to match the
 * two or to undo their match, up to `max-associations` and the `match-max`
 * of each choice.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Match interaction",
  component: "provatia-match-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the matches pressed, as the Selected story does.",
    },
  },
  args: {
    body: MISSIONS,
  },
};

export default META;

/** No match is made. */
export const Default: Story = {};

/** The first control has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** One match is made. */
export const Selected: Story = {
  args: {
    responses: { RESPONSE: { list: { directedPair: [["M", "R1"]] } } },
  },
};

/** The two matches allowed are made, so no other can be. */
export const Disabled: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          directedPair: [
            ["M", "R1"],
            ["L", "R2"],
          ],
        },
      },
    },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-match-interaction response-identifier="RESPONSE" max-associations="1"><qti-prompt>صِل المهمة بالجرم الذي استكشفته.</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="1">مارينر 4</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="R1" match-max="1">المريخ</qti-simple-associable-choice><qti-simple-associable-choice identifier="R2" match-max="1">القمر</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction></div>`,
    responses: { RESPONSE: { list: { directedPair: [["M", "R1"]] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_associations"] } },
};
