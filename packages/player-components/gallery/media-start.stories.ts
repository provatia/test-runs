import type { Meta, StoryObj } from "@storybook/web-components-vite";

// The registry loads the control with the first media that needs it.
import "../src/item/media-start.ts";

import { INDONESIAN } from "../src/locales/indonesian.ts";
import {
  focusOnceUpdated,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the start control shows. */
interface Arguments {
  /** Whether the audio has played, which the browser then let start. */
  readonly played: boolean;
  /** Whether the control has the focus. */
  readonly focused: boolean;
  /** Whether the control speaks Indonesian rather than English. */
  readonly indonesian: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/**
 * The control that starts an audio with `autoplay` and without `controls`,
 * whose start the browser refuses, as one does in a page the candidate has
 * not pressed in.
 */
function render(story: Arguments): HTMLElement {
  const page = document.createElement("div");
  page.dir = story.direction;
  // An audio without a file, which the browser cannot start by itself as
  // the story's play does.
  const media = document.createElement("audio");
  media.autoplay = true;
  // The audio is not played: the browser refuses it, or the story says
  // that it has played.
  media.play = () => {
    if (!story.played) {
      return Promise.reject(new DOMException("Not started", "NotAllowedError"));
    }
    media.dispatchEvent(new Event("playing"));
    return Promise.resolve();
  };
  const control = document.createElement("provatia-media-start");
  control.media = media;
  if (story.indonesian) {
    control.locale = INDONESIAN;
  }
  page.append(media, control);
  if (story.focused) {
    // The control shows once the browser has refused the first play, in
    // the update that follows its first.
    onceUpdated(control, () => {
      focusOnceUpdated(control, (shown) =>
        shown.shadowRoot?.querySelector("button"),
      );
    });
  }
  return page;
}

/**
 * `<provatia-media-start>` starts an audio or a video of content that asks
 * to start by itself and offers no controls, where the browser refuses to
 * start it: a button named "Play", which leaves once the media plays, so
 * that nothing plays it again. The media shows nothing of its own; its
 * volume control stands beside it.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Media start",
  component: "provatia-media-start",
  render,
  parameters: {
    absentStates: {
      disabled:
        "The control is shown only while the media waits to start, when it always can.",
      selected: "The control is a button that holds no state.",
      invalid: "The control takes no value, so none is invalid.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only":
        "Starting media changes no response, so the control stays operable while the attempt is read-only.",
      review: "A review shows media with the content's own attributes.",
    },
  },
  args: {
    played: false,
    focused: false,
    indonesian: false,
    direction: "ltr",
  },
};

export default META;

/** The browser refused to start the audio, which waits for the control. */
export const Default: Story = {};

/** The control has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The audio has played: the control has left, and nothing plays it again. */
export const Played: Story = { args: { played: true } };

/** The control in Indonesian. */
export const Indonesian: Story = { args: { indonesian: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
