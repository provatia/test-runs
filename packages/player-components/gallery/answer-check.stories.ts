import type { AvailableMoves, ItemKey } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { movesWith } from "../samples/attempts.ts";
import "../src/shell/later-components.ts";
import { focusOnceUpdated } from "./support.ts";

/** What a story of the answer check shows. */
interface Arguments {
  /** What the candidate asked for. */
  readonly asked: "end" | "move";
  /** The items answered. */
  readonly answered: readonly string[];
  /** Whether the item on screen can be answered, and is not. */
  readonly unanswered: boolean;
  /** The items flagged. */
  readonly flagged: readonly string[];
  /** The questions of the items that stand for several, by item. */
  readonly questions: AvailableMoves["questions"];
  /** The moves the kernel reports as available, but for the common ones. */
  readonly moves: Partial<AvailableMoves>;
  /** Whether the end waits for every answer. */
  readonly endWaits: boolean;
  /** Whether questions may follow that the moves do not hold. */
  readonly questionsFollow: boolean;
  /** Whether the attempt is being ended. */
  readonly busy: boolean;
  /** Whether the control that ends has the focus. */
  readonly focused: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/** The page before the end that `story` describes, at the fourth question. */
function render(story: Arguments): HTMLElement {
  const check = document.createElement("provatia-answer-check");
  check.moves = movesWith({ next: false, previous: true, ...story.moves });
  check.asked = story.asked;
  check.answered = story.answered as ItemKey[];
  check.unanswered = story.unanswered;
  check.flagged = story.flagged as ItemKey[];
  check.questions = story.questions;
  check.position = "I4" as ItemKey;
  check.endWaits = story.endWaits;
  // As most tests are, whose end this page then names.
  check.timed = true;
  check.questionsFollow = story.questionsFollow;
  check.busy = story.busy;
  check.dir = story.direction;
  if (story.focused) {
    focusOnceUpdated(check, (shown) =>
      shown.shadowRoot?.querySelector('[part="end-test"]'),
    );
  }
  return check;
}

/**
 * `<provatia-answer-check>` is the page that comes before the end: the
 * questions still open, each with a control that opens it, the control that
 * ends, and the way back. It comes also before the next question of a linear
 * part where the one on screen is not answered. Its controls dispatch a
 * `NavigateEvent` or an `EndTestEvent`, and the host does what they ask.
 */
const META: Meta<Arguments> = {
  title: "Shell/Answer check",
  component: "provatia-answer-check",
  render,
  parameters: {
    absentStates: {
      selected: "A control is carried out at once, and none stays selected.",
      invalid: "The page takes no input that could be refused.",
    },
  },
  args: {
    asked: "end",
    answered: ["I1", "I3"],
    unanswered: false,
    flagged: ["I1"],
    questions: {},
    moves: {},
    endWaits: false,
    questionsFollow: false,
    busy: false,
    focused: false,
    direction: "ltr",
  },
};

export default META;

/** Two questions are not answered, and one is flagged. */
export const Default: Story = {};

/**
 * The end waits for every answer, and two questions are not: the page offers
 * no end, and says when it comes.
 */
export const Waits: Story = { args: { endWaits: true } };

/**
 * The end waits for every answer, each question is answered, and a stage of an
 * adaptive section is still to come: the page leads to it.
 */
export const StageToCome: Story = {
  args: {
    answered: ["I1", "I2", "I3", "I4"],
    flagged: [],
    endWaits: true,
    questionsFollow: true,
    moves: { next: true, end_test: false },
  },
};

/**
 * On a phone, two flagged items: one stands for ten questions, of which one is
 * answered, and the other is a page with a long title.
 */
export const SeveralNarrow: Story = {
  parameters: { layout: "none" },
  args: {
    answered: [],
    flagged: ["I1", "I3"],
    questions: { I1: { count: 10, answered: 1 } },
    moves: { titles: { I3: "Mempertanggungjawabkan pilihan" } },
  },
};

/** Every question is answered. */
export const Complete: Story = {
  args: { answered: ["I1", "I2", "I3", "I4"], flagged: [] },
};

/** Another part of the test follows. */
export const EndOfPart: Story = { args: { moves: { end_test_part: true } } };

/** The test is linear, and its last question is not answered. */
export const LinearEnd: Story = {
  args: {
    unanswered: true,
    moves: { items: [], next: true, next_ends_test: true },
  },
};

/** The test is linear, and more questions follow. */
export const LinearEarly: Story = {
  args: { moves: { items: [], next: true } },
};

/** The test is linear, and the question about to be left is not answered. */
export const LinearNext: Story = {
  args: { asked: "move", unanswered: true, moves: { items: [], next: true } },
};

/** The control that ends the test has the focus. */
export const Focused: Story = { args: { focused: true } };

/** The attempt is being ended, so nothing else can be asked for. */
export const Disabled: Story = { args: { busy: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
