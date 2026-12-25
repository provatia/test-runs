import type { Meta, StoryObj } from "@storybook/react-vite";

import { Highlight } from "../src/components/highlight.tsx";
import { NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** Why the highlighter has no story of a state of a control. */
const NO_CONTROL = "The highlighter marks text, which takes no action.";

/**
 * `Highlight` is the highlighter, a native `mark` over the words that say
 * what needs someone now. It marks nothing else, so that a screen without
 * yellow is one on which all is well.
 */
const META: Meta<typeof Highlight> = {
  title: "Controls/Highlight",
  component: Highlight,
  parameters: {
    absentStates: {
      focused: NO_CONTROL,
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      invalid: NO_CONTROL,
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": NO_CONTROL,
      review: NO_RESPONSE,
    },
  },
  args: { children: "3 people are waiting" },
};

export default META;

type Story = StoryObj<typeof Highlight>;

/** The highlighter in a heading, and in the text beside a thing. */
export const Default: Story = {
  render: (args) => (
    <>
      <h1>
        <Highlight>4 people</Highlight> need you
      </h1>
      <p>
        Year 12, ends at 11:00. <Highlight {...args} />
      </p>
    </>
  ),
};

/** The highlighter over words that go on to the next line. */
export const Wrapped: Story = {
  render: (args) => (
    <div style={{ width: "min-content", overflowWrap: "break-word" }}>
      <h1>
        <Highlight>4 people</Highlight> need you
      </h1>
      <p>
        <Highlight {...args} />
      </p>
    </div>
  ),
};

/** The highlighter in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Highlight {...args} />
    </RightToLeftFrame>
  ),
};
