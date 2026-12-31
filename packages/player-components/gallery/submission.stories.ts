import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { itemMarkup } from "../samples/items.ts";
import "../src/shell/later-components.ts";
import { focusOnceUpdated } from "./support.ts";

/** What a story of the submission shows. */
interface Arguments {
  /** How many more submissions count, where they are limited. */
  readonly left: number | undefined;
  /** Whether the item takes no more answers. */
  readonly isClosed: boolean;
  /** Whether the answer that stands is the one last checked. */
  readonly isChecked: boolean;
  /** Whether the answer before the one that stands is. */
  readonly isCheckedBefore: boolean;
  /** Whether a check is under way. */
  readonly busy: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the control has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** A submission component showing `story`. */
function render(story: Arguments): HTMLElement {
  const submission = document.createElement("provatia-submission");
  submission.markup = itemMarkup("<p>Which planet is nearest the Sun?</p>");
  submission.asks = true;
  submission.shows = true;
  submission.left = story.left;
  submission.isClosed = story.isClosed;
  submission.isChecked = story.isChecked;
  submission.isCheckedBefore = story.isCheckedBefore;
  submission.busy = story.busy;
  submission.dir = story.direction;
  if (story.focused) {
    focusOnceUpdated(submission, (shown) =>
      shown.shadowRoot?.querySelector("button"),
    );
  }
  return submission;
}

/**
 * `<provatia-submission>` stands beneath a question of a test part that
 * submits each item: a control that has the answer checked, how many checks
 * are left, and a status that says that the answer was checked, and has a
 * screen reader hear the feedback that came with it.
 */
const META: Meta<Arguments> = {
  title: "Shell/Submission",
  component: "provatia-submission",
  render,
  parameters: {
    absentStates: {
      selected: "A check is an action, which nothing selects.",
      invalid:
        "What an answer lacks stands beside its interaction, and in the notices.",
    },
  },
  args: {
    left: 2,
    isClosed: false,
    isChecked: false,
    isCheckedBefore: false,
    busy: false,
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** Two checks are left. */
export const Default: Story = {};

/** The control has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** Nothing limits the checks. */
export const Unlimited: Story = { args: { left: undefined } };

/** The next check is the last, or the only one. */
export const Last: Story = { args: { left: 1 } };

/** The answer that stands was checked, and is once more after a change. */
export const Checked: Story = { args: { left: 1, isChecked: true } };

/** The candidate changed the answer while it was checked. */
export const CheckedBefore: Story = {
  args: { left: 1, isCheckedBefore: true },
};

/** The answer is final. */
export const Final: Story = {
  args: { left: 0, isChecked: true, isClosed: true },
};

/** A check is under way, so none can be asked for. */
export const Disabled: Story = { args: { busy: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
