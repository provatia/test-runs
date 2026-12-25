import type { ItemKey } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  focusOnceUpdated,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the progress shows. */
interface Arguments {
  /** Whether the question on screen is flagged. */
  readonly flagged: boolean;
  /** Whether the list is open. */
  readonly open: boolean;
  /** Whether the control that opens the list has the focus. */
  readonly focused: boolean;
  /** Whether a move is in progress. */
  readonly busy: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the first item is a page of instructions, which asks for no answer. */
  readonly instructions: boolean;
  /** Whether the item on screen is a page that stands for no question. */
  readonly titled: boolean;
  /** Whether the answered questions have labelled choices. */
  readonly labels: boolean;
  /** Whether the test part is navigated in linear mode. */
  readonly linear: boolean;
}

type Story = StoryObj<Arguments>;

/** The questions of the test the stories show. */
const ITEMS = Array.from(
  { length: 20 },
  (_, index) => `I${String(index + 1)}` as ItemKey,
);

/**
 * A progress at the seventh question, or at a page before the first, in the
 * navigation that holds it.
 */
function render(story: Arguments): HTMLElement {
  const progress = document.createElement("provatia-progress");
  if (story.titled) {
    progress.titles = { I1: "Instructions" };
  } else {
    progress.numbers = { first: 7, last: 7 };
  }
  progress.lastNumber = ITEMS.length;
  progress.items = story.linear ? [] : ITEMS;
  progress.answered = ITEMS.filter(
    (_, index) =>
      index < 9 && index !== 4 && !(story.instructions && index === 0),
  );
  progress.chosenLabels = story.labels
    ? { I1: ["B"], I2: ["D"], I3: ["A"], I4: ["A", "C"], I6: ["E"] }
    : {};
  progress.withoutInteraction = story.instructions ? ITEMS.slice(0, 1) : [];
  progress.flagged = ITEMS.filter(
    (_, index) => index === 2 || (story.flagged && index === 6),
  );
  progress.position = (story.titled ? "I1" : "I7") as ItemKey;
  progress.busy = story.busy;
  const navigation = document.createElement("provatia-navigation");
  navigation.moves = {
    next: true,
    previous: !story.linear,
    items: progress.items as ItemKey[],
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
  navigation.append(progress);
  navigation.dir = story.direction;
  const place = (shown: HTMLElement) =>
    shown.shadowRoot?.querySelector<HTMLElement>('[part="place"]');
  if (story.open) {
    // The list opens above the navigation, a row higher with a title.
    navigation.style.marginBlockStart = story.titled ? "24rem" : "20rem";
    onceUpdated(progress, () => {
      place(progress)?.click();
    });
  }
  if (story.focused) {
    focusOnceUpdated(progress, place);
  }
  return navigation;
}

/**
 * `<provatia-progress>` shows the number of the question on screen and of the
 * last of its test part, with how many of those the candidate may open are
 * answered and how many are not, opens the list of them, and flags the
 * question on screen. Each question of the list is answered or not, and flagged
 * or not, in words for assistive technology too. In a test part navigated in
 * linear mode, it shows the numbers alone.
 */
const META: Meta<Arguments> = {
  title: "Shell/Progress",
  component: "provatia-progress",
  render,
  parameters: {
    absentStates: {
      invalid: "The progress takes no input that could be refused.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": "The progress takes no input that could be read-only.",
      review: "A review shows no item on screen, so no progress.",
    },
  },
  args: {
    flagged: false,
    open: false,
    focused: false,
    busy: false,
    direction: "ltr",
    instructions: false,
    titled: false,
    labels: false,
    linear: false,
  },
};

export default META;

/** The seventh of twenty questions is on screen. */
export const Default: Story = {};

/** The list is open: eight questions are answered, and one is flagged. */
export const List: Story = { args: { open: true } };

/** The question on screen is flagged. */
export const Selected: Story = { args: { flagged: true } };

/** The control that opens the list has the focus. */
export const Focused: Story = { args: { focused: true } };

/** A move is in progress, so no question of the list can be opened. */
export const Disabled: Story = { args: { open: true, busy: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { open: true, direction: "rtl" } };

/**
 * The first item is a page of instructions, counted neither answered nor not,
 * and listed without the edge of an open question or the tick of an answered
 * one.
 */
export const Instructions: Story = { args: { open: true, instructions: true } };

/**
 * The page on screen stands for no question: its title stands in the place of
 * a number, and the item after it is the first question.
 */
export const Titled: Story = { args: { open: true, titled: true } };

/**
 * The answered questions show the labels of the choices chosen, one of them
 * two, in place of the tick; the eighth and ninth have no labels.
 */
export const Labels: Story = { args: { open: true, labels: true } };

/** A test part navigated in linear mode shows the numbers alone. */
export const LinearPart: Story = { args: { linear: true } };
