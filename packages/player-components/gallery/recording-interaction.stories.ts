import type { QtiValue } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { type InteractionArguments, showInteraction } from "./support.ts";

/** What a story of the recording interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /** Whether the candidate may end the recording, and hear it. */
  readonly playback: boolean;
}

type Story = StoryObj<Arguments>;

/**
 * An item renderer showing one recording interaction of 15 seconds of
 * preparation and 45 of response.
 */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-recording-interaction",
    `<qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="15" data-response-seconds="45" data-playback="${String(story.playback)}"><qti-prompt>${story.prompt}</qti-prompt><qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction>`,
    ["single", "file"],
    "button",
    story,
  );
}

/** A response holding a recording of a few bytes. */
const RECORDED: Readonly<Record<string, QtiValue>> = {
  RESPONSE: {
    base: {
      file: { name: "recording.m4a", mime: "audio/mp4", data: btoa("ftyp") },
    },
  },
};

/**
 * `<provatia-recording-interaction>` shows the recording interaction
 * `urn:provatia:interaction:recording` inside the item renderer: what the
 * microphone is for, then the preparation and the recording, each with the
 * time left, and then that the answer is recorded. The gallery's browser
 * refuses its fake microphone, so that a story shows the same state on any
 * machine; the unit tests of the component, with a microphone granted, see
 * the preparation and the recording.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Recording interaction",
  component: "provatia-recording-interaction",
  render,
  parameters: {
    absentStates: {
      default:
        "The browser's request for the microphone comes first, which the gallery's browser refuses at once, as the Refused story shows.",
      focused:
        "The control that asks again appears once the browser has answered, after the story is drawn, and wears the focus ring of the part button.",
      selected: "Nothing is chosen: the recording is the answer.",
      disabled: "Nothing disables the control that asks again.",
      invalid: "A recording is always a valid answer, or none.",
    },
  },
  args: {
    prompt: "Describe the town you grew up in.",
    playback: false,
  },
};

export default META;

/** The microphone is refused, and the control that asks again shown. */
export const Refused: Story = {};

/** The answer is recorded. */
export const Recorded: Story = { args: { responses: RECORDED } };

/** The answer is recorded, and the candidate may hear it. */
export const Playback: Story = {
  args: { responses: RECORDED, playback: true },
};

/** The item takes no answer any more, and none was recorded. */
export const ReadOnly: Story = { args: { readOnly: true } };

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "صف المدينة التي نشأت فيها.",
    rightToLeft: true,
    responses: RECORDED,
  },
};
