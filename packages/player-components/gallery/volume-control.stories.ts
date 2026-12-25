import type { Meta, StoryObj } from "@storybook/web-components-vite";

// The registry loads the control with the first media it shows.
import "../src/item/volume-control.ts";

import {
  focusOnceUpdated,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the volume control shows. */
interface Arguments {
  /** The volume of the audio, from 0 to 1. */
  readonly volume: number;
  /** Whether the range has the focus. */
  readonly focused: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/**
 * The volume of an audio, which shows nothing else: the browser's own
 * controls are drawn outside the tokens.
 */
function render(story: Arguments): HTMLElement {
  const page = document.createElement("div");
  page.dir = story.direction;
  const media = document.createElement("audio");
  media.src = "sounds/tone.wav";
  const control = document.createElement("provatia-volume-control");
  control.media = media;
  page.append(media, control);
  onceUpdated(control, () => {
    media.volume = story.volume;
  });
  if (story.focused) {
    focusOnceUpdated(control, (shown) =>
      shown.shadowRoot?.querySelector("input"),
    );
  }
  return page;
}

/**
 * `<provatia-volume-control>` sets the volume of an audio or a video, from 0
 * to 100% in steps of 10% that the arrow keys move, named "Volume" and read
 * with its value. It stands beside the controls of each audio and video the
 * player shows, among those of a media interaction, and each media shown
 * after it starts at the volume set last.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Volume control",
  component: "provatia-volume-control",
  render,
  parameters: {
    absentStates: {
      disabled:
        "The control stands only beside the media it sets, which always takes a volume.",
      selected:
        "The range shows the volume set, as the Lowered story does, and nothing is selected.",
      invalid: "Every value of the range is a volume, so none is invalid.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only":
        "The volume changes how the media sounds, never a response, so it stays operable while the attempt is read-only.",
      review:
        "A review plays its media as the attempt did, with the same control.",
    },
  },
  args: {
    volume: 1,
    focused: false,
    direction: "ltr",
  },
};

export default META;

/** The audio plays at its full volume. */
export const Default: Story = {};

/** The range has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The candidate has lowered the volume to 50%. */
export const Lowered: Story = { args: { volume: 0.5 } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
