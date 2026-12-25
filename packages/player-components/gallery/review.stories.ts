import type {
  AttemptReview,
  ItemKey,
  ResponseId,
} from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import "../src/later-components.ts";
import { reviewOf } from "../samples/attempts.ts";
import { itemMarkup, RESPONSE_DECLARATION } from "../samples/items.ts";
import { SAVE_STATE_IN_INDICATOR } from "./support.ts";

/** What a story of the review shows. */
interface Arguments {
  /** What the kernel returns for the review. */
  readonly review: AttemptReview;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/** The item the stories review, with its explanation. */
const RED_PLANET = itemMarkup(
  `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is known as the red planet?</qti-prompt><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice></qti-choice-interaction><qti-feedback-block outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show"><qti-content-body><p>The iron oxide of its dust makes Mars look red.</p></qti-content-body></qti-feedback-block>`,
  RESPONSE_DECLARATION,
);

/** The review of `story`. */
function render(story: Arguments): HTMLElement {
  const shown = document.createElement("provatia-review");
  shown.base = location.origin;
  shown.review = story.review;
  shown.dir = story.direction;
  return shown;
}

/** Why the review has no story of a state of a control. */
const NO_CONTROL =
  "The review takes no input: each item it shows is read-only.";

/**
 * `<provatia-review>` shows what the kernel returns for the review of a
 * completed attempt: that the attempt is complete, the test feedback shown
 * at its end, and each item the review policy lets the candidate review,
 * under its number and read-only, with the candidate's
 * responses and their inline feedback, and, where the kernel returns
 * solutions, the item again with its correct responses, its score, and last
 * its explanation, the feedback blocks the kernel shows.
 */
const META: Meta<Arguments> = {
  title: "Shell/Review",
  component: "provatia-review",
  render,
  parameters: {
    absentStates: {
      focused: NO_CONTROL,
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      invalid: NO_CONTROL,
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_CONTROL,
    },
  },
  args: { review: reviewOf([]), direction: "ltr" },
};

export default META;

/**
 * The review policy lets the candidate review no item: the review shows
 * that the attempt is complete, with the test feedback.
 */
export const Default: Story = {};

/**
 * An item reviewed with its correct response, its score, and its
 * explanation, a question the candidate did not open, and one the review may
 * not show.
 */
export const Review: Story = {
  args: {
    review: reviewOf(
      [
        {
          item: "I1" as ItemKey,
          number: 1,
          markup: RED_PLANET,
          stimuli: [],
          portable_custom_interactions: [],
          responses: {
            ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
          },
          correct_responses: {
            ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
          },
          outcomes: {
            SCORE: { base: { float: 1 } },
            MAXSCORE: { base: { float: 1 } },
          },
        },
      ],
      [2],
      [3],
    ),
  },
};

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
