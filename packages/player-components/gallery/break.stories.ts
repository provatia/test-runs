import type { RemainingTime } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import type { BreakSnapshot } from "../src/shell/breaks.ts";
import "../src/shell/breaks.ts";
import { focusOnceUpdated } from "./support.ts";

/** What a story of the screen of a break shows. */
interface Arguments {
  /** The attempt as it stands. */
  readonly snapshot: BreakSnapshot;
  /** Whether a return is asked for that the kernel has not answered. */
  readonly busy: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the control that returns has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** The time left in the test. */
function ofTest(seconds: number): RemainingTime {
  return { unit: "test", identifier: "T1", seconds, running: true };
}

/**
 * A break with nine minutes left, in a delivery that ends in an hour, before
 * the time of the test.
 */
const ON_BREAK: BreakSnapshot = {
  breaks: { state: "running", secondsLeft: 540 },
  timers: [ofTest(4500)],
  untilDeliveryEnd: 3600,
  deliveryEndComesFirst: true,
  isConnected: true,
};

/** The screen of `story`. */
function render(story: Arguments): HTMLElement {
  const screen = document.createElement("provatia-break");
  screen.snapshot = story.snapshot;
  screen.busy = story.busy;
  screen.dir = story.direction;
  if (story.focused) {
    focusOnceUpdated(screen, (shown) =>
      shown.shadowRoot?.querySelector("button"),
    );
  }
  return screen;
}

/**
 * `<provatia-break>` stands in the place of the question while the candidate
 * is on a break: that their time stands still, the time left of the breaks
 * where they are limited, the time until the delivery's end where it has
 * one, and the control that returns. A status region tells as the last
 * minute of the breaks begins, and as the break is over, after which the
 * question stays hidden until the candidate asks for it. The complete player
 * loads it with the first attempt that grants breaks.
 */
const META: Meta<Arguments> = {
  title: "Shell/Break",
  component: "provatia-break",
  render,
  parameters: {
    absentStates: {
      selected: "The control that returns is not on or off.",
      invalid: "The screen takes no value that could be invalid.",
    },
  },
  args: { snapshot: ON_BREAK, busy: false, direction: "ltr", focused: false },
};

export default META;

/** Nine minutes of breaks are left. */
export const Default: Story = {};

/** The control that returns has the focus. */
export const Focused: Story = { args: { focused: true } };

/** A return is asked for, and the connection is gone. */
export const Disabled: Story = {
  args: { snapshot: { ...ON_BREAK, isConnected: false }, busy: true },
};

/** Nothing limits the breaks, and the delivery has no end. */
export const Unlimited: Story = {
  args: {
    snapshot: {
      ...ON_BREAK,
      breaks: { state: "running", secondsLeft: undefined },
      untilDeliveryEnd: undefined,
      deliveryEndComesFirst: false,
    },
  },
};

/** The last minute has begun, and the connection is gone. */
export const LastMinuteOffline: Story = {
  args: {
    snapshot: {
      ...ON_BREAK,
      breaks: { state: "running", secondsLeft: 58 },
      isConnected: false,
    },
  },
};

/** The limit has ended the break, and the time of the test runs. */
export const Over: Story = {
  args: {
    snapshot: {
      ...ON_BREAK,
      breaks: { state: "none", secondsLeft: 0 },
      timers: [ofTest(1500)],
      deliveryEndComesFirst: false,
    },
  },
};

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
