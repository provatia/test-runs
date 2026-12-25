import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the media interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /**
   * Whether the media starts on its own, offering no control that pauses
   * it, as a listening question that plays once does.
   */
  readonly autostart: boolean;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one media interaction of a tone, of two plays. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-media-interaction",
    `<qti-media-interaction response-identifier="RESPONSE" min-plays="1" ${story.autostart ? 'autostart="true" data-qti-media-player-controls="none"' : 'autostart="false"'} max-plays="2"><qti-prompt>${story.prompt}</qti-prompt><audio src="sounds/tone.wav"/></qti-media-interaction>`,
    ["single", "integer"],
    "[data-play]",
    story,
  );
}

/**
 * `<provatia-media-interaction>` shows a `qti-media-interaction` inside the
 * item renderer: a control that plays and pauses the media, and the plays
 * counted, each when it starts, up to `max-plays`. Each play dispatches a
 * `MediaPlayedEvent`.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Media interaction",
  component: "provatia-media-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "The plays counted are shown beside the control, as the Played story does, and nothing is selected.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only":
        "Read-only, the controls refuse a play, as the Disabled story shows once the plays are spent.",
      review:
        "A review shows the plays counted read-only, its controls refusing a play as in the Disabled story.",
    },
  },
  args: {
    prompt: "Listen to the tone, which you may play twice.",
    autostart: false,
  },
};

export default META;

/** The media is not played. */
export const Default: Story = {};

/**
 * The media starts on its own, without a control that pauses it, so the
 * candidate starts it, and that play is the one `autostart` asked for.
 */
export const AutostartWaiting: Story = {
  args: { prompt: "Listen to the tone.", autostart: true },
};

/** The control has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** The media has played once. */
export const Played: Story = {
  args: { responses: { RESPONSE: { base: { integer: 1 } } } },
};

/** The media has played twice, the most it may, so the control refuses. */
export const Disabled: Story = {
  args: { responses: { RESPONSE: { base: { integer: 2 } } } },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "استمع إلى النغمة، ويمكنك تشغيلها مرتين.",
    rightToLeft: true,
    responses: { RESPONSE: { base: { integer: 1 } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_plays"] } },
};
