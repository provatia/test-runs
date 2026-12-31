import type {
  AttemptId,
  AttemptStatus,
  ItemKey,
  ItemView,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";
import { ENGLISH } from "@provatia/player-components/locales";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  loadLaterComponents,
} from "../src/index.ts";
import { holdClock, serveAttempt, STAND_IN_KERNEL } from "./kernel-stand-in.ts";

/** What a story of the complete player shows. */
interface Arguments {
  /**
   * The candidate session token of the attempt the stand-in serves, or
   * empty for none.
   */
  readonly token: string;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the clock that counts the time left stands. */
  readonly isClockHeld: boolean;
  /** What the candidate pressed, a selector within the player's timers. */
  readonly pressed: string | undefined;
  /** Whether the story is of the attempt's end, which the kernel brings. */
  readonly ends: boolean;
}

type Story = StoryObj<Arguments>;

/** The token of the attempt in progress the stories show. */
const IN_PROGRESS = "gallery-in-progress";

/** The token of the attempt the kernel moves on as its item's time ends. */
const MOVED_ON = "gallery-moved-on";

/** The token of the attempt the kernel ends as its time does. */
const TIMED_OUT = "gallery-timed-out";

/** The token of the attempt with times, saved answers, and tools. */
const EQUIPPED = "gallery-equipped";

/** The token of the same attempt as its times end. */
const ENDING = "gallery-ending";

/** The token of the attempt that grants breaks. */
const WITH_BREAKS = "gallery-with-breaks";

/** The token of that attempt on one. */
const ON_BREAK = "gallery-on-break";

/** The token of the completed attempt the stories show. */
const COMPLETED = "gallery-completed";

/** The items of the test the stories show. */
const ITEMS = ["I1", "I2", "I3"] as ItemKey[];

/** The item the stories show, a choice of planets. */
const RED_PLANET = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="red-planet" title="Red planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is known as the red planet?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** The second item of the stories, which the kernel moves on to. */
const LARGEST_PLANET = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="largest-planet" title="Largest planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is the largest?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Jupiter</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** The status of an attempt of the stories in the state `state`. */
function status(state: AttemptStatus["state"]): AttemptStatus {
  return {
    attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvw" as AttemptId,
    state,
    version: 1,
    ...(state === "completed" ? {} : { position: ITEMS[0] }),
    position_change: state === "completed" ? "ended" : "started",
    awaiting_stage: false,
    remaining_times: [],
    time_warning_minutes: 5,
  };
}

/**
 * The view of the item `item` of `markup`, one of `ITEMS`, in a part whose
 * items the candidate may move to are `items`, none in a linear part, with the
 * attempt `current`.
 */
function itemView(
  current: AttemptStatus,
  item: ItemKey,
  markup: string,
  items: readonly ItemKey[],
): ItemView {
  return {
    ...current,
    item,
    number: ITEMS.indexOf(item) + 1,
    test_part_last_number: ITEMS.length,
    markup,
    stimuli: [],
    rubric_blocks: [],
    revision: 0,
    responses: {},
    portable_custom_interactions: [],
    moves: {
      next: true,
      previous: false,
      items: [...items],
      first_number: 1,
      answered: [],
      chosen_labels: {},
      without_interaction: [],
      closed_unanswered: [],
      end_test_part: false,
      end_test: true,
      next_submits: false,
      next_needs_response: false,
      next_ends_test: false,
    },
    item_state: "interacting",
    submission_shows: false,
    submission_mode: "individual",
    validate_responses: false,
    test_feedback: [],
    comments_allowed: false,
    end_waits_for_answers: false,
    asset_urls_valid_seconds: 5400,
  };
}

serveAttempt(IN_PROGRESS, {
  status: status("in_progress"),
  item: itemView(status("in_progress"), "I1" as ItemKey, RED_PLANET, ITEMS),
});

/** The attempt of {@link MOVED_ON} at its first item, whose time runs. */
const TIMED: AttemptStatus = {
  ...status("in_progress"),
  remaining_times: [
    {
      unit: "item",
      identifier: "I1",
      title: "Red planet",
      seconds: 1,
      running: true,
    },
  ],
};

/** That attempt once the kernel has moved it on to its second item. */
const MOVED: AttemptStatus = {
  ...status("in_progress"),
  version: 2,
  position: "I2" as ItemKey,
  position_change: "time_limit_elapsed",
};

serveAttempt(MOVED_ON, {
  status: TIMED,
  item: itemView(TIMED, "I1" as ItemKey, RED_PLANET, []),
  moved: {
    status: MOVED,
    item: itemView(MOVED, "I2" as ItemKey, LARGEST_PLANET, []),
  },
});

serveAttempt(TIMED_OUT, {
  status: TIMED,
  item: itemView(TIMED, "I1" as ItemKey, RED_PLANET, []),
  moved: {
    status: {
      ...status("completed"),
      version: 2,
      position_change: "time_limit_elapsed",
    },
    review: {
      ...status("completed"),
      asset_urls_valid_seconds: 5400,
      result_status: "final",
      review_policy: "none",
      test_feedback: [],
      not_presented: [],
      not_reviewable: [],
      items: [],
    },
  },
});

for (const [token, section, test] of [
  [EQUIPPED, 1782, 5400],
  [ENDING, 192, 280],
] as const) {
  const timed: AttemptStatus = {
    ...status("in_progress"),
    position: "I2" as ItemKey,
    remaining_times: [
      {
        unit: "test",
        identifier: "T1",
        title: "Planets",
        seconds: test,
        running: true,
      },
      {
        unit: "section",
        identifier: "S1",
        title: "Listening",
        seconds: section,
        running: true,
      },
    ],
  };
  const view = itemView(timed, "I2" as ItemKey, RED_PLANET, ITEMS);
  serveAttempt(token, {
    status: timed,
    item: {
      ...view,
      ...(token === EQUIPPED
        ? { submission_shows: true, submissions_left: 2 }
        : {}),
      responses: {
        ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
      },
      moves: {
        ...view.moves,
        previous: true,
        answered: ["I1", "I2"] as ItemKey[],
      },
    },
    supports: {
      active: ["note-taking-on-screen"],
      offered: ["text-appearance", "line-reader", "note-taking-on-screen"],
      prohibited: [],
    },
  });
}

/** The status of the attempt that grants ten minutes of breaks. */
const GRANTED: AttemptStatus = {
  ...status("in_progress"),
  breaks: { seconds_left: 600 },
};

serveAttempt(WITH_BREAKS, {
  status: GRANTED,
  item: itemView(GRANTED, "I1" as ItemKey, RED_PLANET, ITEMS),
});

serveAttempt(ON_BREAK, {
  status: {
    ...status("suspended"),
    breaks: { seconds_left: 540, current: "gallery-break" as SaveId },
    seconds_until_delivery_end: 3600,
    delivery_end_comes_first: true,
  },
});

serveAttempt(COMPLETED, {
  status: status("completed"),
  review: {
    ...status("completed"),
    asset_urls_valid_seconds: 5400,
    result_status: "final",
    review_policy: "responses",
    test_feedback: [],
    not_presented: [],
    not_reviewable: [],
    items: [
      {
        item: "I1" as ItemKey,
        number: 1,
        markup: RED_PLANET,
        stimuli: [],
        portable_custom_interactions: [],
        responses: {
          ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
        },
      },
    ],
  },
});

/** The complete player of `story`. */
function render(story: Arguments): HTMLElement {
  if (story.isClockHeld) {
    holdClock();
  }
  const player = document.createElement("provatia-player");
  player.baseUrl = STAND_IN_KERNEL;
  player.token = story.token;
  player.dir = story.direction;
  if (story.ends) {
    // The tests look at a story once nothing in it is busy.
    player.ariaBusy = "true";
    player.addEventListener(AttemptCompletedEvent.type, () => {
      player.ariaBusy = null;
    });
  }
  const { pressed } = story;
  if (pressed !== undefined) {
    player.addEventListener(
      AttemptLoadedEvent.type,
      () => {
        const timers = player.shadowRoot?.querySelector("provatia-timers");
        void player.updateComplete
          .then(() => timers?.updateComplete)
          .then(() => {
            timers?.shadowRoot?.querySelector<HTMLElement>(pressed)?.click();
          });
      },
      { once: true },
    );
  }
  return player;
}

/** Why the complete player has no story of a state of one of its parts. */
const IN_ITS_PARTS =
  "The complete player shows this state through the component it renders for it, whose entry shows the state.";

/**
 * `<provatia-player>` opens the attempt its candidate session token is for,
 * from the kernel its `base-url` names, and shows it with the other public
 * components: the item, the navigation, the progress, the page before the end,
 * the timers, the toolbar, the save indicator, the notices, the comment, and,
 * once the attempt is completed, the review. The stories open their attempts
 * from a stand-in of the kernel, which saves nothing.
 */
const META: Meta<Arguments> = {
  title: "Shell/Player",
  component: "provatia-player",
  // The player loads them after its first question, and a story is shown whole.
  loaders: [() => loadLaterComponents(ENGLISH)],
  render,
  parameters: {
    // The player is as wide as the page, whose room it gives its regions.
    layout: "fullscreen",
    absentStates: {
      focused: IN_ITS_PARTS,
      selected: IN_ITS_PARTS,
      disabled: IN_ITS_PARTS,
      invalid: IN_ITS_PARTS,
    },
  },
  args: {
    token: IN_PROGRESS,
    direction: "ltr",
    isClockHeld: false,
    pressed: undefined,
    ends: false,
  },
};

export default META;

/** The first of three items is on screen, unanswered. */
export const Default: Story = {};

/** The attempt is completed, and its review shows the candidate's response. */
export const Review: Story = { args: { token: COMPLETED } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };

/**
 * An attempt with time limits, saved answers, and supports, one of them on:
 * the tools, what is saved, and the times stand in one bar, and beneath the
 * question the control that has its answer checked.
 */
export const Equipped: Story = { args: { token: EQUIPPED, isClockHeld: true } };

/**
 * The same on a phone: what is saved and the times come first, the tools
 * follow, and the moves keep one line.
 */
export const EquippedNarrow: Story = {
  ...Equipped,
  globals: { viewport: { value: "mobile1" } },
};

/** The same on a page written right to left. */
export const EquippedRightToLeft: Story = {
  args: { ...Equipped.args, direction: "rtl" },
};

/** The times end, and are highlighted. */
export const TimeEnding: Story = { args: { token: ENDING, isClockHeld: true } };

/** The candidate has hidden the times. */
export const TimeHidden: Story = {
  args: { ...Equipped.args, pressed: "button" },
};

/** The candidate is granted breaks, for which the toolbar has a control. */
export const WithBreaks: Story = { args: { token: WITH_BREAKS } };

/** The candidate is on a break: nothing of the question is in the page. */
export const OnBreak: Story = { args: { token: ON_BREAK, isClockHeld: true } };

/**
 * The page gives no candidate session token, so the player tells that it
 * has no test to show.
 */
export const NoAttempt: Story = { args: { token: "" } };

/** The same on a page written right to left. */
export const NoAttemptRightToLeft: Story = {
  args: { token: "", direction: "rtl" },
};

/**
 * The time of the first question of a linear part ended, and the kernel
 * moved the candidate on to the second, which the notices say once.
 */
export const MovedOnByTime: Story = { args: { token: MOVED_ON } };

/**
 * The time of the attempt ended, on a page written right to left: the player
 * tells that it has, and that every answer is saved.
 */
export const EndedRightToLeft: Story = {
  args: { token: TIMED_OUT, direction: "rtl", ends: true },
};
