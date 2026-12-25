import type { Meta, StoryObj } from "@storybook/react-vite";

import { CheckboxGroup } from "../src/components/checkbox-group.tsx";
import { FocusFrame, RightToLeftFrame } from "./support.tsx";

/** The choices of the stories: the roles of a staff member. */
const OPTIONS = [
  {
    value: "author",
    label: "Author",
    description: "Imports and previews content, and assembles tests.",
  },
  {
    value: "marker",
    label: "Marker",
    description: "Marks responses, and sees no candidate's name.",
  },
];

/**
 * `CheckboxGroup` is a group of native checkboxes under one label, of which
 * any number is checked, each a stop of the Tab key with what its choice
 * means. Where one choice excludes the others, `RadioGroup` or `Select`
 * serves.
 */
const META: Meta<typeof CheckboxGroup> = {
  title: "Controls/Checkbox group",
  component: CheckboxGroup,
  args: { label: "Roles", options: OPTIONS, value: [] },
};

export default META;

type Story = StoryObj<typeof CheckboxGroup>;

/** A group with nothing chosen. */
export const Default: Story = {};

/** A group with the focus on its first choice, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="input">
      <CheckboxGroup {...args} />
    </FocusFrame>
  ),
};

/** A group with one of its choices chosen. */
export const Selected: Story = { args: { value: ["marker"] } };

/** A group that takes no choice until it is possible. */
export const Disabled: Story = {
  args: { value: ["marker"], isDisabled: true },
};

/** A group whose choice is refused, with the reason. */
export const Invalid: Story = {
  args: { errorMessage: "Choose one role at least." },
};

/** A group in a page laid out from right to left. */
export const RightToLeft: Story = {
  args: { value: ["marker"] },
  render: (args) => (
    <RightToLeftFrame>
      <CheckboxGroup {...args} />
    </RightToLeftFrame>
  ),
};
