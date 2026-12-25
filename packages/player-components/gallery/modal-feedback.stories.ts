import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { type ActiveSupports, NO_SUPPORTS } from "../src/index.ts";
import "../src/later-components.ts";
import { SAVE_STATE_IN_INDICATOR } from "./support.ts";
import { READS_ALOUD } from "./supports.ts";

/** Why the modal feedback has no story of a state of a choice. */
const NO_CHOICE =
  "The dialog's controls continue the test and read the feedback aloud: neither is ever unavailable, nor takes a response.";

/** What a story of the modal feedback shows. */
interface Arguments {
  /** The title of the item's modal feedback, if it has one. */
  readonly title: string | undefined;
  /** The content of the item's modal feedback. */
  readonly content: string;
  /** The supports turned on for the candidate. */
  readonly supports: ActiveSupports;
}

type Story = StoryObj<Arguments>;

/** The markup of an item whose modal feedback, titled `title`, holds `content`. */
function itemMarkup({ title, content }: Arguments): string {
  return `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="nearest" title="Nearest planet" adaptive="false" time-dependent="false"><qti-item-body><p>Which planet is nearest the Sun?</p></qti-item-body><qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="nearest"${title === undefined ? "" : ` title="${title}"`}>${content}</qti-modal-feedback></qti-assessment-item>`;
}

/** The modal feedback of an item whose feedback holds `story.content`. */
function render(story: Arguments): HTMLElement {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.base = location.origin;
  feedback.markup = itemMarkup(story);
  feedback.supports = story.supports;
  return feedback;
}

/**
 * `<provatia-modal-feedback>` shows the modal feedback of an item the
 * kernel presents in a modal dialog labelled as feedback: each feedback
 * with its title as a heading, and a button that closes the dialog to
 * continue. It opens once for each presentation of the item.
 */
const META: Meta<Arguments> = {
  title: "Shell/Modal feedback",
  component: "provatia-modal-feedback",
  render,
  parameters: {
    absentStates: {
      focused:
        "The dialog moves the focus to its title as it opens, which is no control and has no ring, as the Default story shows.",
      selected: NO_CHOICE,
      disabled: NO_CHOICE,
      invalid: NO_CHOICE,
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only":
        "A read-only item renderer shows its modal feedback after its body, in no dialog, as its ReadOnly story shows.",
      review:
        "A review shows each item's modal feedback after its body, in no dialog.",
    },
  },
  args: {
    supports: NO_SUPPORTS,
    title: "Nearest planet",
    content:
      "<qti-content-body><p>Mercury orbits nearest the Sun.</p></qti-content-body>",
  },
};

export default META;

/** The dialog of an item's modal feedback, open, with its title. */
export const Default: Story = {};

/** The dialog of modal feedback without a title, which says what it is. */
export const Untitled: Story = { args: { title: undefined } };

/** Read-aloud offers a button that reads the feedback aloud. */
export const ReadAloud: Story = { args: { supports: READS_ALOUD } };

/** The feedback is written right to left. */
export const RightToLeft: Story = {
  args: {
    content:
      '<qti-content-body><div dir="rtl" xml:lang="ar"><p>عطارد هو أقرب الكواكب إلى الشمس.</p></div></qti-content-body>',
  },
};
