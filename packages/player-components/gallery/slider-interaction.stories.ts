import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_CONSTRAINT,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the slider interaction shows. */
interface Arguments extends InteractionArguments {
  /** The body of the item, holding one slider interaction. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** A slider from 0 to 10 in steps of 2, with `attributes` added. */
function slider(prompt: string, attributes = ""): string {
  return `<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="10" step="2" step-label="true"${attributes}><qti-prompt>${prompt}</qti-prompt></qti-slider-interaction>`;
}

/** An item renderer showing one slider interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-slider-interaction",
    story.body,
    ["single", "integer"],
    "input",
    story,
  );
}

/**
 * `<provatia-slider-interaction>` shows a `qti-slider-interaction` inside
 * the item renderer: a range whose value the candidate chooses at its
 * steps, with the pointer, a touch, or the arrow keys, shown beside it once
 * chosen.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Slider interaction",
  component: "provatia-slider-interaction",
  render,
  parameters: {
    absentStates: {
      disabled: "Nothing disables the range.",
      invalid: NO_CONSTRAINT,
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the recorded response as the value chosen, as the Selected story does.",
    },
  },
  args: {
    body: slider("About how many moons larger than 1,000 km orbit Saturn?"),
  },
};

export default META;

/** No value is chosen. */
export const Default: Story = {};

/** The range has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** A value is chosen and shown beside the range. */
export const Selected: Story = {
  args: { responses: { RESPONSE: { base: { integer: 6 } } } },
};

/** A vertical range, which runs from the bottom. */
export const Vertical: Story = {
  args: {
    body: slider(
      "How many of Saturn's moons are larger than 1,000 km?",
      ' orientation="vertical"',
    ),
    responses: { RESPONSE: { base: { integer: 6 } } },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar">${slider("كم قمرًا يزيد قطره على ألف كيلومتر يدور حول زحل؟")}</div>`,
    responses: { RESPONSE: { base: { integer: 6 } } },
  },
};
