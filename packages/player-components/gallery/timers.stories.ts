import type { Meta, StoryObj } from "@storybook/web-components-vite";

import type { RemainingTime } from "../src/index.ts";
import {
  focusOnceUpdated,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the timers shows. */
interface Arguments {
  /** The seconds left in each time limit, with the unit it limits. */
  readonly timers: readonly RemainingTime[];
  /** Whether the candidate has hidden the time. */
  readonly hidden: boolean;
  /** Whether the time has the focus. */
  readonly focused: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/** The time left in the test. */
function test(seconds: number): RemainingTime {
  return { unit: "test", identifier: "planets", title: "The planets", seconds };
}

/** Timers showing the time left of `story`. */
function render(story: Arguments): HTMLElement {
  const timers = document.createElement("provatia-timers");
  timers.timers = story.timers;
  timers.warningMinutes = 5;
  timers.dir = story.direction;
  const toggle = (shown: HTMLElement) =>
    shown.shadowRoot?.querySelector<HTMLButtonElement>('[part="time"]');
  if (story.hidden) {
    onceUpdated(timers, () => {
      toggle(timers)?.click();
    });
  }
  if (story.focused) {
    focusOnceUpdated(timers, toggle);
  }
  return timers;
}

/** Why the timers have no story of a state of a control. */
const NO_INPUT =
  "The time is the timers' one control, which is never unavailable and takes no response.";

/**
 * `<provatia-timers>` shows the time left before the attempt ends, and before
 * that the time left in each part of the test that ends sooner, beside its
 * title. A press hides the time and shows it again; it comes back by itself,
 * highlighted, once 5 minutes are left.
 */
const META: Meta<Arguments> = {
  title: "Shell/Timers",
  component: "provatia-timers",
  render,
  parameters: {
    absentStates: {
      disabled: NO_INPUT,
      invalid: NO_INPUT,
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost":
        "The attempt controller counts the timers down by the device's clock whether or not the connection is lost.",
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_INPUT,
      review: "A completed attempt has no active time limit.",
    },
  },
  args: {
    timers: [test(4500)],
    hidden: false,
    focused: false,
    direction: "ltr",
  },
};

export default META;

/** An hour and a quarter are left in the test. */
export const Default: Story = {};

/** The section on screen ends in 10 minutes, and the test later. */
export const Section: Story = {
  args: {
    timers: [
      test(4500),
      { unit: "section", identifier: "S1", title: "Warm-up", seconds: 600 },
    ],
  },
};

/** 5 minutes are left, and highlighted. */
export const LastMinutes: Story = { args: { timers: [test(300)] } };

/** The time has the focus. */
export const Focused: Story = { args: { focused: true } };

/** The candidate has hidden the time. */
export const Selected: Story = { args: { hidden: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
