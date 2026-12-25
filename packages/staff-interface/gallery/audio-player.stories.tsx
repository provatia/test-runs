import type { Meta, StoryObj } from "@storybook/react-vite";

import { AudioPlayer } from "../src/components/audio-player.tsx";
import { NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `AudioPlayer` plays a recording, as a candidate's spoken answer to its
 * marker: a button that plays and pauses it, named by what it does now, two
 * that move it 10 seconds back and forward, and the place reached of its
 * length, which the browser reads from the file.
 */
const META: Meta<typeof AudioPlayer> = {
  title: "Controls/Audio player",
  component: AudioPlayer,
  parameters: {
    absentStates: {
      focused: "Each control is a button, whose Focused story shows its ring.",
      selected: "A player holds no selection.",
      disabled:
        "The controls wait, disabled, only until the browser has read the recording's length.",
      invalid: "A player holds no value to refuse.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused:
        "A recording the browser cannot play is told as the Unplayable story shows.",
      "read-only": "A player changes no value.",
      review: NO_RESPONSE,
    },
  },
  args: {
    source: new URL("../test/recordings/aac-in-mp4.m4a", import.meta.url).href,
    label: "Recording 1",
    playLabel: "Play",
    pauseLabel: "Pause",
    backLabel: "Back 10 seconds",
    forwardLabel: "Forward 10 seconds",
    placeText: (reached, length) => `${reached} of ${length}`,
    unplayableText:
      "This browser cannot play this recording. Save it, and play it in another browser.",
  },
};

export default META;

type Story = StoryObj<typeof AudioPlayer>;

/** A recording of 45 seconds, at its start. */
export const Default: Story = {};

/** A file the browser cannot play. */
export const Unplayable: Story = {
  args: { source: "data:audio/mp4;base64,AAAA" },
};

/** Laid out from right to left. */
export const RightToLeft: Story = {
  decorators: [
    (Story) => (
      <RightToLeftFrame>
        <Story />
      </RightToLeftFrame>
    ),
  ],
};
