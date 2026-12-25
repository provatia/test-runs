import type { Snapshot } from "@provatia/attempt-controller";
import type {
  ItemKey,
  ItemView,
  RemainingTime,
  ResponseId,
} from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { snapshotOf } from "../samples/attempts.ts";
import type { MinimumTimeHold } from "../src/index.ts";
import { SAVE_STATE_IN_INDICATOR } from "./support.ts";

/** What a story of the notices shows. */
interface Arguments {
  /** The attempt as it stands, but for what the stories have in common. */
  readonly snapshot: Partial<Snapshot>;
  /** The attempt as it stood before, where the story shows a change. */
  readonly before: Partial<Snapshot> | undefined;
  /** Whether the candidate is told that they cannot come back. */
  readonly oneWay: boolean;
  /** Whether the move asked for is held back until the question is answered. */
  readonly held: boolean;
  /** The end the kernel refused because a minimum time has not passed. */
  readonly minimumTimeHold: MinimumTimeHold | undefined;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/** The time left in the test. */
const LEFT: RemainingTime = {
  unit: "test",
  identifier: "planets",
  title: "The planets",
  seconds: 300,
};

/** The notices of the attempt `story` describes, at its third question. */
function render(story: Arguments): HTMLElement {
  const notices = document.createElement("provatia-notices");
  const shown = (snapshot: Partial<Snapshot>): Snapshot =>
    snapshotOf(
      {
        item: "I3" as ItemKey,
        number: 3,
        moves: { items: ["I1", "I2", "I3"] as ItemKey[] },
      },
      snapshot,
    );
  if (story.before === undefined) {
    notices.snapshot = shown(story.snapshot);
  } else {
    notices.snapshot = shown(story.before);
    // The notices tell what changed from the snapshot they showed before.
    void notices.updateComplete.then(() => {
      notices.snapshot = shown(story.snapshot);
    });
  }
  notices.oneWay = story.oneWay;
  notices.held = story.held;
  notices.minimumTimeHold = story.minimumTimeHold;
  notices.dir = story.direction;
  return notices;
}

/** Why the notices have no story of a state of a control. */
const NO_CONTROL = "The notices are no control: they take no input.";

/**
 * `<provatia-notices>` tells the candidate what they have to know besides the
 * question, from the snapshots of the attempt controller: what is left of the
 * time, what becomes of their answers without a connection, which answer was
 * not saved, and what to do before going on. None needs a dismissal, and
 * assistive technology announces each as it appears.
 */
const META: Meta<Arguments> = {
  title: "Shell/Notices",
  component: "provatia-notices",
  render,
  parameters: {
    absentStates: {
      focused: NO_CONTROL,
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost":
        "The notice of a lost connection comes after 3 seconds, which a story would wait for; the tests of the notices do.",
      saved: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_CONTROL,
      review: "A review has nothing the candidate must know besides.",
    },
  },
  args: {
    snapshot: { timers: [LEFT] },
    before: undefined,
    oneWay: false,
    held: false,
    minimumTimeHold: undefined,
    direction: "ltr",
  },
};

export default META;

/** 5 minutes are left of the test. */
export const Default: Story = {};

/** The question is the first of a part navigated in linear mode. */
export const LinearPart: Story = { args: { snapshot: {}, oneWay: true } };

/** The answer to the question on screen breaks a constraint. */
export const Invalid: Story = {
  args: {
    snapshot: {
      brokenConstraints: { ["RESPONSE" as ResponseId]: ["min_choices"] },
    },
  },
};

/** The move asked for waits until the question on screen is answered. */
export const HeldMove: Story = { args: { snapshot: {}, held: true } };

/** A proxy refused an answer, which the candidate is to give again. */
export const Unsent: Story = { args: { snapshot: { hasUnsent: true } } };

/** The kernel refused an answer that came after its question had closed. */
export const Refused: Story = {
  args: {
    snapshot: {
      refusals: [
        {
          item: "I2" as ItemKey,
          response: "RESPONSE" as ResponseId,
          value: { base: null },
          problem: {
            type: "about:blank",
            title: "Conflict",
            status: 409,
            code: "item_not_open",
            detail: "the item is closed",
          },
        },
      ],
    },
  },
};

/** The end of the test was refused, as its minimum time has 20 minutes to go. */
export const MinimumTime: Story = {
  args: {
    snapshot: {},
    minimumTimeHold: { holds: "test_end", seconds: 1_200 },
  },
};

/**
 * The time of the second question ended, and the kernel moved the candidate
 * on to the third: they are told once.
 */
export const QuestionTimeEnded: Story = {
  args: {
    before: {
      timers: [
        LEFT,
        {
          unit: "item",
          identifier: "I2",
          title: "Largest planet",
          seconds: 0,
        },
      ],
      item: {
        item: "I2" as ItemKey,
        number: 2,
        moves: { items: [] as ItemKey[] },
      } as ItemView,
    },
    snapshot: { timers: [LEFT], positionChange: "time_limit_elapsed" },
  },
};

/** The attempt is suspended. */
export const Suspended: Story = { args: { snapshot: { state: "suspended" } } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
