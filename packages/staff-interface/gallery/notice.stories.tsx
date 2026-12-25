import type { Meta, StoryObj } from "@storybook/react-vite";

import { Notice } from "../src/components/notice.tsx";
import { NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `Notice` reports what an operation did, which a screen reader announces
 * when it is free, or why it was refused, which it announces at once.
 */
const META: Meta<typeof Notice> = {
  title: "Controls/Notice",
  component: Notice,
  parameters: {
    absentStates: {
      focused: "A notice is announced where it appears, and takes no focus.",
      selected: "A notice holds no selection.",
      disabled: "A notice takes no action to disable.",
      invalid:
        "A notice holds no value to refuse; the Error story reports a refusal.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": "A notice takes no value.",
      review: NO_RESPONSE,
    },
  },
  args: { children: "The examination is published." },
};

export default META;

type Story = StoryObj<typeof Notice>;

/** What an operation did. */
export const Default: Story = {};

/** Why an operation was refused. */
export const Error: Story = {
  args: {
    tone: "error",
    children: "The kernel did not answer; publish the examination again.",
  },
};

/** A notice in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Notice {...args} />
    </RightToLeftFrame>
  ),
};
