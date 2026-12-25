import { MAX_COMMENT_BYTES } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import "../src/later-components.ts";
import {
  focusOnceUpdated,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the comment shows. */
interface Arguments {
  /** The comment the kernel saved, if any. */
  readonly comment: string | undefined;
  /** Whether the kernel refused the comment last asked to save. */
  readonly refused: boolean;
  /** Whether the comment takes no change. */
  readonly readOnly: boolean;
  /** Text the candidate types and asks to save, if any. */
  readonly typed: string | undefined;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the field has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** A comment component showing `story.comment`. */
function render(story: Arguments): HTMLElement {
  const comment = document.createElement("provatia-comment");
  comment.comment = story.comment;
  comment.refused = story.refused;
  comment.readOnly = story.readOnly;
  comment.dir = story.direction;
  const { typed } = story;
  if (typed !== undefined) {
    onceUpdated(comment, () => {
      const field = comment.shadowRoot?.querySelector("textarea");
      if (field != null) {
        field.value = typed;
      }
      comment.shadowRoot?.querySelector("button")?.click();
    });
  }
  if (story.focused) {
    focusOnceUpdated(comment, (shown) =>
      shown.shadowRoot?.querySelector("textarea"),
    );
  }
  return comment;
}

/**
 * `<provatia-comment>` holds the candidate's comment on the item on
 * screen, where the item allows comments: a field showing the comment
 * saved, and a control that asks the host to save the field's text. A
 * status says that a comment is saved, that the text is longer than the
 * kernel saves, or that the kernel refused it; while the attempt is
 * suspended, the comment is read-only.
 */
const META: Meta<Arguments> = {
  title: "Shell/Comment",
  component: "provatia-comment",
  render,
  parameters: {
    absentStates: {
      selected: "A comment is text, which nothing selects.",
      disabled:
        "The player shows the comment only where the item allows comments; while the attempt is suspended it is read-only, as the Read-only story shows.",
      held: "A comment is not held on the device: the kernel saves it, as the Saved story shows.",
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      review: "A review shows no comment.",
    },
  },
  args: {
    comment: undefined,
    refused: false,
    readOnly: false,
    typed: undefined,
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** No comment is saved. */
export const Default: Story = {};

/** The field has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The kernel saved the candidate's comment. */
export const Saved: Story = {
  args: { comment: "Question 2 has two correct answers" },
};

/** The candidate asked to save a text longer than the kernel saves. */
export const Invalid: Story = {
  args: { typed: "x".repeat(MAX_COMMENT_BYTES + 1) },
};

/** The kernel refused the comment the candidate asked to save. */
export const Refused: Story = {
  args: { comment: "Check units", refused: true },
};

/** The attempt is suspended, so the comment takes no change. */
export const ReadOnly: Story = {
  args: { comment: "Check units", readOnly: true },
};

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
