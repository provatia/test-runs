import type { Meta, StoryObj } from "@storybook/react-vite";

import { RadioGroup } from "../src/components/radio-group.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** The choices of the stories: how an examination settles two marks. */
const OPTIONS = [
  { value: "higher", label: "The higher of the two" },
  { value: "lower", label: "The lower of the two" },
  { value: "mean", label: "The mean of the two" },
];

/**
 * `RadioGroup` is a group of native radio buttons: one stop of the Tab
 * key, in which the arrow keys move and choose. It shows every choice at
 * once, for a few choices worth comparing, where `Select` shows the one
 * chosen. It starts with none chosen when its value is `undefined`.
 */
const META: Meta<typeof RadioGroup> = {
  title: "Controls/Radio group",
  component: RadioGroup,
  parameters: {
    absentStates: {
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A radio group has no read-only state; a choice that cannot change is shown as text.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Score of two marks that differ",
    options: OPTIONS,
    value: undefined,
    description: "When they differ by no more than the tolerance.",
  },
};

export default META;

type Story = StoryObj<typeof RadioGroup>;

/** A group with nothing chosen. */
export const Default: Story = {};

/** A group with the focus on its first choice, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="input">
      <RadioGroup {...args} />
    </FocusFrame>
  ),
};

/** A choice chosen. */
export const Selected: Story = { args: { value: "mean" } };

/** A group each of whose choices says what it means. */
export const Described: Story = {
  args: {
    label: "How a candidate moves through the test",
    options: [
      {
        value: "nonlinear",
        label: "Freely",
        description: "To any question, in any order.",
      },
      {
        value: "linear",
        label: "In order",
        description: "From each question to the next, never back.",
      },
    ],
    value: "nonlinear",
    description: "The same for every section.",
  },
};

/** A group that takes no choice until it is possible. */
export const Disabled: Story = { args: { value: "mean", isDisabled: true } };

/** A group whose choice is refused, with the reason. */
export const Invalid: Story = {
  args: { errorMessage: "Choose how two marks that differ are resolved." },
};

/** A group in a page laid out from right to left. */
export const RightToLeft: Story = {
  args: { value: "mean" },
  render: (args) => (
    <RightToLeftFrame>
      <RadioGroup {...args} />
    </RightToLeftFrame>
  ),
};
