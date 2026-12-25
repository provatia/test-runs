import type { Meta, StoryObj } from "@storybook/web-components-vite";

import type { SaveIndicatorState } from "../src/index.ts";

/** What a story of the save indicator shows. */
interface Arguments {
  /** The state the indicator shows. */
  readonly state: SaveIndicatorState;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/** A save indicator showing the state of `story`. */
function render(story: Arguments): HTMLElement {
  const indicator = document.createElement("provatia-save-indicator");
  indicator.state = story.state;
  indicator.dir = story.direction;
  return indicator;
}

/** Why the indicator has no story of a state of a control. */
const NO_CONTROL = "The indicator is no control: it takes no input.";

/**
 * `<provatia-save-indicator>` tells the candidate in a word or two where their
 * answers stand, a status announced to assistive technology as it changes, but
 * for an answer on its way. What a candidate has to know besides is in
 * `<provatia-notices>`.
 */
const META: Meta<Arguments> = {
  title: "Shell/Save indicator",
  component: "provatia-save-indicator",
  render,
  parameters: {
    absentStates: {
      default: "Until the candidate gives an answer, the indicator is empty.",
      focused: NO_CONTROL,
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      invalid: NO_CONTROL,
      "read-only": NO_CONTROL,
      review:
        "The indicator tells where the answers stand, which a review leaves as they were.",
    },
  },
  args: { state: "saving", direction: "ltr" },
};

export default META;

/** An answer is on its way to the kernel. */
export const Held: Story = {};

/** An answer is held on the device while the connection is lost. */
export const HeldWhileTheConnectionIsLost: Story = { args: { state: "kept" } };

/** The kernel has saved every answer. */
export const Saved: Story = { args: { state: "saved" } };

/** The kernel refused an answer, or nothing but the page holds it. */
export const Refused: Story = { args: { state: "unsaved" } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
