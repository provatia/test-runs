import type { AvailableMoves, ItemKey } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { focusOnceUpdated, SAVE_STATE_IN_INDICATOR } from "./support.ts";

/** The moves between the first and the last question. */
const MOVES: AvailableMoves = {
  next: true,
  previous: true,
  items: ["I1", "I2", "I3"] as ItemKey[],
  answered: [],
  chosen_labels: {},
  without_interaction: [],
  closed_unanswered: [],
  end_test_part: false,
  end_test: true,
  next_submits: false,
  next_needs_response: false,
  next_ends_test: false,
};

/** What a story of the navigation shows. */
interface Arguments {
  /** The moves the kernel reports as available. */
  readonly moves: AvailableMoves;
  /** Whether a move is in progress. */
  readonly busy: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the first control has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** A navigation showing the moves of `story`. */
function render(story: Arguments): HTMLElement {
  const navigation = document.createElement("provatia-navigation");
  navigation.moves = story.moves;
  navigation.busy = story.busy;
  navigation.dir = story.direction;
  if (story.focused) {
    focusOnceUpdated(navigation, (shown) =>
      shown.shadowRoot?.querySelector("button"),
    );
  }
  return navigation;
}

/**
 * `<provatia-navigation>` leads back and on as the kernel reports, and, where
 * no question follows, to the page that comes before the end, with what the
 * host places in it between the two, such as a `<provatia-progress>`. A control
 * dispatches a `NavigateEvent` or a `CheckAnswersEvent`, and the host does what
 * it asks. While a move is in progress the controls keep the focus and ask for
 * nothing.
 */
const META: Meta<Arguments> = {
  title: "Shell/Navigation",
  component: "provatia-navigation",
  render,
  parameters: {
    absentStates: {
      selected: "A move is made at once; no control stays selected.",
      invalid: "A move the kernel offers is never invalid.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only":
        "A move the candidate may not make is left out, never shown read-only.",
      review:
        "The navigation shows whichever moves it is given, so a review needs no form of its own.",
    },
  },
  args: {
    moves: MOVES,
    busy: false,
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** Between the first and the last question. */
export const Default: Story = {};

/** At the first question: the candidate cannot move back. */
export const FirstItem: Story = {
  args: { moves: { ...MOVES, previous: false } },
};

/** At the last question, the page that comes before the end is next. */
export const LastItem: Story = { args: { moves: { ...MOVES, next: false } } };

/** In a linear part, the end is offered beside the next question. */
export const LinearPart: Story = {
  args: { moves: { ...MOVES, previous: false, items: [] } },
};

/** At the last question of a linear part, only the end is left. */
export const LinearEnd: Story = {
  args: {
    moves: { ...MOVES, previous: false, items: [], next_ends_test: true },
  },
};

/**
 * The first control has the focus, as after the candidate moves to it with
 * the keyboard.
 */
export const Focused: Story = { args: { focused: true } };

/** A move is in progress, so no other can be asked for. */
export const Disabled: Story = { args: { busy: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
