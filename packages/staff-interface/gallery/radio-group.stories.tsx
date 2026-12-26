import type { Meta, StoryObj } from "@storybook/react-vite";

import { RadioGroup } from "../src/components/radio-group.tsx";
import { FocusFrame, RightToLeftFrame } from "./support.tsx";

/** The choices of the stories: what candidates try before they start. */
const OPTIONS = [
  { value: "none", label: "None" },
  { value: "sound", label: "Sound" },
  { value: "sound_and_microphone", label: "Sound and microphone" },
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
  args: {
    label: "Device check before Start",
    options: OPTIONS,
    value: undefined,
    description: "What candidates try on the computer they sit at.",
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
export const Selected: Story = { args: { value: "sound" } };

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
export const Disabled: Story = { args: { value: "sound", isDisabled: true } };

/** A group whose choice is refused, with the reason. */
export const Invalid: Story = {
  args: { errorMessage: "Choose what candidates try." },
};

/** A group in a page laid out from right to left. */
export const RightToLeft: Story = {
  args: { value: "sound" },
  render: (args) => (
    <RightToLeftFrame>
      <RadioGroup {...args} />
    </RightToLeftFrame>
  ),
};
