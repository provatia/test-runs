import type {
  AttemptReview,
  ItemKey,
  ResponseId,
  ReviewedItem,
} from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import "../src/shell/later-components.ts";
import { reviewOf } from "../samples/attempts.ts";
import { itemMarkup, RESPONSE_DECLARATION } from "../samples/items.ts";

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

/** The item, answered as is correct, for one point. */
const REVIEWED: ReviewedItem = {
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
};

/** Why the review has no story of a state of a control. */
const NO_CONTROL =
  "The review takes no input: each item it shows is read-only.";

/**
 * `<provatia-review>` shows what the kernel returns for the review of a
 * completed attempt: the test feedback shown at its end, and each item the
 * review policy lets the candidate review, under its number and read-only, with
 * the candidate's responses and their inline feedback, its score, and last its
 * explanation, the feedback blocks the kernel shows. Where the kernel returns
 * solutions, words beneath each choice say which is correct, and an item of
 * another kind comes again with its correct responses where the candidate's
 * differ.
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
 * An item answered wrongly, reviewed with its correct response, its score, and
 * its explanation, a question the candidate did not open, and one the review
 * may not show.
 */
export const Review: Story = {
  args: {
    review: reviewOf(
      [
        {
          ...REVIEWED,
          responses: {
            ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceA" } },
          },
          outcomes: {
            SCORE: { base: { float: 0 } },
            MAXSCORE: { base: { float: 1 } },
          },
        },
      ],
      [2],
      [3],
    ),
  },
};

/**
 * A question that was annulled, which comes without a correct response and an
 * explanation: that everyone has its points stands above the answer.
 */
export const Annulled: Story = {
  args: {
    review: reviewOf([
      {
        item: "I1" as ItemKey,
        number: 1,
        markup: itemMarkup(
          `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet has two moons?</qti-prompt><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice></qti-choice-interaction>`,
          RESPONSE_DECLARATION,
        ),
        stimuli: [],
        portable_custom_interactions: [],
        responses: {
          ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceA" } },
        },
        annulled: true,
        outcomes: {
          SCORE: { base: { float: 1 } },
          MAXSCORE: { base: { float: 1 } },
        },
      },
    ]),
  },
};

/**
 * An essay whose score is still awaited, and a question that has its score: a
 * notice says so first, and the essay in the place of its score.
 */
export const Awaited: Story = {
  args: {
    review: {
      ...reviewOf([
        {
          item: "I1" as ItemKey,
          number: 1,
          markup: itemMarkup(
            `<qti-extended-text-interaction response-identifier="RESPONSE"><qti-prompt>Why does Mars look red?</qti-prompt></qti-extended-text-interaction>`,
            `<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>`,
          ),
          stimuli: [],
          portable_custom_interactions: [],
          responses: {
            ["RESPONSE" as ResponseId]: {
              base: { string: "Its dust holds iron oxide, which is red." },
            },
          },
          correct_responses: { ["RESPONSE" as ResponseId]: { base: null } },
          outcomes: {},
          unsettled_outcomes: ["SCORE"],
        },
        { ...REVIEWED, item: "I2" as ItemKey, number: 2 },
      ]),
      result_status: "pending_external_scoring",
    },
  },
};

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
