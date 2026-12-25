import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the associate interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** Planets and moons to pair, up to `maxAssociations` pairs. */
function bodies(maxAssociations: number): string {
  return `<qti-associate-interaction response-identifier="RESPONSE" min-associations="1" max-associations="${String(maxAssociations)}"><qti-prompt>Pair each planet with one of its moons.</qti-prompt><qti-simple-associable-choice identifier="Mars" match-max="1">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="Phobos" match-max="1">Phobos</qti-simple-associable-choice><qti-simple-associable-choice identifier="Jupiter" match-max="1">Jupiter</qti-simple-associable-choice><qti-simple-associable-choice identifier="Io" match-max="1">Io</qti-simple-associable-choice></qti-associate-interaction>`;
}

/** An item renderer showing one associate interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-associate-interaction",
    story.body,
    ["multiple", "pair"],
    ".provatia-pick",
    story,
  );
}

/**
 * `<provatia-associate-interaction>` shows a `qti-associate-interaction`
 * inside the item renderer: the candidate pairs its choices, pressing one
 * and then another, up to `max-associations` pairs, each choice in as many
 * as its `match-max` allows. The pairs made are listed, each with a control
 * that undoes it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Associate interaction",
  component: "provatia-associate-interaction",
  render,
  parameters: {
    absentStates: {
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the pairs listed, as the Selected story does.",
    },
  },
  args: {
    body: bodies(2),
  },
};

export default META;

/** No pair is made. */
export const Default: Story = {};

/** The first choice has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** One pair is made. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { list: { pair: [["Mars", "Phobos"]] } } } },
};

/** The two pairs allowed are made, so no choice can be pressed. */
export const Disabled: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          pair: [
            ["Mars", "Phobos"],
            ["Jupiter", "Io"],
          ],
        },
      },
    },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-associate-interaction response-identifier="RESPONSE" max-associations="2"><qti-prompt>صِل كل كوكب بأحد أقماره.</qti-prompt><qti-simple-associable-choice identifier="Mars" match-max="1">المريخ</qti-simple-associable-choice><qti-simple-associable-choice identifier="Phobos" match-max="1">فوبوس</qti-simple-associable-choice></qti-associate-interaction></div>`,
    responses: { RESPONSE: { list: { pair: [["Mars", "Phobos"]] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_associations"] } },
};
