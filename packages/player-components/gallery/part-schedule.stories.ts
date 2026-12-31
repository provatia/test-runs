import type { Meta, StoryObj } from "@storybook/web-components-vite";

import type { PartScheduleSnapshot } from "../src/shell/part-schedule.ts";
import "../src/shell/part-schedule.ts";

/** What a story of the part schedule shows. */
interface Arguments {
  /** The attempt as it stands. */
  readonly snapshot: PartScheduleSnapshot;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/**
 * The part awaited, "Bahasa Inggris", 15 minutes before it opens, after the
 * candidate ended the part before.
 */
const AWAITED: PartScheduleSnapshot = {
  positionChange: "moved",
  untilOpening: 900,
  status: {
    awaiting_test_part: {
      identifier: "english",
      number: 2,
      title: "Bahasa Inggris",
      opens_at: "2026-12-19T02:25:00Z",
    },
  },
};

/** The part that closed before the candidate started. */
const MATH = { identifier: "math", title: "Matematika Dasar", number: 1 };

/** The part schedule of `story`. */
function render(story: Arguments): HTMLElement {
  const schedule = document.createElement("provatia-part-schedule");
  schedule.snapshot = story.snapshot;
  schedule.dir = story.direction;
  return schedule;
}

/** Why the part schedule has no story of a state of a control. */
const NO_CONTROL = "The part schedule is no control: it takes no input.";

/**
 * `<provatia-part-schedule>` stands in the place of the question while the
 * attempt awaits the opening of a test part: the part's title, the time of
 * day it opens in the time zone of the device, and the time until then,
 * which assistive technology does not announce as it changes. Before the
 * first question, and while a part is awaited, it names the test parts that
 * closed before the candidate started, for which no time is added. A status
 * region tells as the part opens. The player loads it with the first attempt
 * that has a schedule to tell of.
 */
const META: Meta<Arguments> = {
  title: "Shell/Part schedule",
  component: "provatia-part-schedule",
  render,
  parameters: {
    absentStates: {
      focused:
        "The part's title takes the focus without a mark, as the heading of a page does.",
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      invalid: NO_CONTROL,
    },
  },
  args: { snapshot: AWAITED, direction: "ltr" },
};

export default META;

/** The part "Bahasa Inggris" opens in 15 minutes. */
export const Default: Story = {};

/** The part awaited has no title, and is named the next part. */
export const Untitled: Story = {
  args: {
    snapshot: {
      ...AWAITED,
      status: {
        ...AWAITED.status,
        awaiting_test_part: {
          identifier: "english",
          number: 2,
          opens_at: "2026-12-19T02:25:00Z",
        },
      },
    },
  },
};

/**
 * At the first question of the attempt, the part "Matematika Dasar" had
 * closed before the candidate started.
 */
export const ClosedBeforeStart: Story = {
  args: {
    snapshot: {
      positionChange: "started",
      untilOpening: undefined,
      status: { test_parts_closed_before_start: [MATH] },
    },
  },
};

/**
 * The candidate started after "Matematika Dasar" closed, and awaits the
 * next part.
 */
export const AwaitedAfterClosedParts: Story = {
  args: {
    snapshot: {
      ...AWAITED,
      positionChange: "started",
      status: { ...AWAITED.status, test_parts_closed_before_start: [MATH] },
    },
  },
};

/**
 * The page is written right to left, and the part awaited and the one that
 * closed before have Arabic names.
 */
export const RightToLeft: Story = {
  args: {
    direction: "rtl",
    snapshot: {
      ...AWAITED,
      positionChange: "started",
      status: {
        awaiting_test_part: {
          identifier: "reading",
          number: 2,
          title: "القراءة",
          opens_at: "2026-12-19T02:25:00Z",
        },
        test_parts_closed_before_start: [
          { identifier: "math", title: "الرياضيات", number: 1 },
        ],
      },
    },
  },
};
