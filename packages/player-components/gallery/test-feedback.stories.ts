import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { type ActiveSupports, NO_SUPPORTS } from "../src/index.ts";
import "../src/later-components.ts";
import { SAVE_STATE_IN_INDICATOR } from "./support.ts";
import { READS_ALOUD } from "./supports.ts";

/** Why the test feedback has no story of a state of a control. */
const NO_CONTROLS =
  "The test feedback shows content the kernel returns, with no control but the one that reads it aloud, which is a button as any other.";

/** What a story of the test feedback shows. */
interface Arguments {
  /** The markup of each test feedback shown. */
  readonly feedback: readonly string[];
  /** The supports turned on for the candidate. */
  readonly supports: ActiveSupports;
}

type Story = StoryObj<Arguments>;

/** A test feedback with `attributes`, whose content is `content`. */
function testFeedback(content: string, attributes = ""): string {
  return `<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="PART_ONE" show-hide="show" identifier="complete"${attributes}><qti-content-body>${content}</qti-content-body></qti-test-feedback>`;
}

/** The test feedback component showing `story.feedback`. */
function render(story: Arguments): HTMLElement {
  const feedback = document.createElement("provatia-test-feedback");
  feedback.base = location.origin;
  feedback.feedback = story.feedback;
  feedback.supports = story.supports;
  return feedback;
}

/**
 * `<provatia-test-feedback>` shows the test feedback the kernel returns,
 * during the test or at the end of a test part or of the test: each in a
 * section of its own, its title as a heading, in a region labelled as
 * feedback.
 */
const META: Meta<Arguments> = {
  title: "Shell/Test feedback",
  component: "provatia-test-feedback",
  render,
  parameters: {
    absentStates: {
      focused: NO_CONTROLS,
      selected: NO_CONTROLS,
      disabled: NO_CONTROLS,
      invalid: NO_CONTROLS,
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_CONTROLS,
      review:
        "A review shows the test feedback the kernel returns for it, as the Default story does.",
    },
  },
  args: {
    supports: NO_SUPPORTS,
    feedback: [
      testFeedback(
        "<p>Part 1 complete. Part 2 asks about the outer planets.</p>",
        ' title="Part 1"',
      ),
    ],
  },
};

export default META;

/** The feedback at the end of a test part, with its title. */
export const Default: Story = {};

/** Read-aloud offers a button that reads the feedback aloud. */
export const ReadAloud: Story = { args: { supports: READS_ALOUD } };

/** The feedback is written right to left. */
export const RightToLeft: Story = {
  args: {
    feedback: [
      testFeedback(
        '<div dir="rtl" xml:lang="ar"><p>اكتمل الجزء الأول. يسأل الجزء الثاني عن الكواكب الخارجية.</p></div>',
      ),
    ],
  },
};
