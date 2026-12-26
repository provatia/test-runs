import type { ItemKey } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { movesWith } from "../samples/attempts.ts";
import { ENGLISH } from "../src/locales/english.ts";
import { focusOnceUpdated, onceUpdated } from "./support.ts";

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
  /** The title of the item on screen, where it stands for no question. */
  readonly title: string | undefined;
  /** Whether the answered questions have labelled choices. */
  readonly labels: boolean;
  /** Whether the third item stands for ten questions. */
  readonly several: boolean;
  /** Whether the test part is navigated in linear mode. */
  readonly linear: boolean;
  /** What the host calls the end, where it has words of its own. */
  readonly endTest: string | undefined;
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
  if (story.title !== undefined) {
    progress.titles = { I1: story.title };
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
  progress.questions = story.several ? { I3: { count: 10, answered: 1 } } : {};
  progress.withoutInteraction = story.instructions ? ITEMS.slice(0, 1) : [];
  progress.flagged = ITEMS.filter(
    (_, index) => index === 2 || (story.flagged && index === 6),
  );
  progress.position = (story.title === undefined ? "I7" : "I1") as ItemKey;
  progress.busy = story.busy;
  const navigation = document.createElement("provatia-navigation");
  navigation.moves = movesWith(
    story.linear ? { items: [] } : { previous: true },
  );
  if (story.endTest !== undefined) {
    const { strings } = ENGLISH;
    navigation.locale = {
      ...ENGLISH,
      strings: {
        ...strings,
        navigation: { ...strings.navigation, endTest: story.endTest },
      },
    };
  }
  navigation.append(progress);
  navigation.dir = story.direction;
  const place = (shown: HTMLElement) =>
    shown.shadowRoot?.querySelector<HTMLElement>('[part="place"]');
  if (story.open) {
    // The list opens above the navigation, a row higher with a title, and as
    // high as it can be with an item of several questions on a phone.
    navigation.style.marginBlockStart = story.several
      ? "26rem"
      : story.title === undefined
        ? "20rem"
        : "24rem";
    onceUpdated(progress, () => place(progress)?.click());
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
    },
  },
  args: {
    flagged: false,
    open: false,
    focused: false,
    busy: false,
    direction: "ltr",
    instructions: false,
    title: undefined,
    labels: false,
    several: false,
    linear: false,
    endTest: undefined,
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
export const Titled: Story = { args: { open: true, title: "Instructions" } };

/**
 * The answered questions show the labels of the choices chosen, one of them
 * two, in place of the tick; the eighth and ninth have no labels.
 */
export const Labels: Story = { args: { open: true, labels: true } };

/**
 * On a phone, the third item stands for ten questions, of which one is
 * answered, and is flagged; the first is a page with a long title.
 */
export const SeveralNarrow: Story = {
  parameters: { layout: "none" },
  args: { open: true, title: "Mempertanggungjawabkan pilihan", several: true },
};

/** A test part navigated in linear mode shows the numbers alone. */
export const LinearPart: Story = { args: { linear: true } };

/**
 * The end is offered early, in the words of a host, which leave no room beside
 * them on a phone: the numbers stand above the moves.
 */
export const EarlyEndNarrow: Story = {
  parameters: { layout: "none" },
  args: { linear: true, endTest: "Finish and hand in the paper" },
};

/**
 * A page of a linear part, on a phone: its title, which may be of any length,
 * stands whole above the moves.
 */
export const LongTitleNarrow: Story = {
  parameters: { layout: "none" },
  args: {
    linear: true,
    title: "Perkenalan diri: jawab dengan berbicara",
    endTest: "Akhiri ujian",
  },
};
