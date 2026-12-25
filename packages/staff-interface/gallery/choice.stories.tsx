import type { Meta, StoryObj } from "@storybook/react-vite";

import { Choice } from "../src/components/choice.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `Choice` is one native radio button or checkbox with its label, for a group
 * whose choices stand beside more than their labels, as each option of a
 * question stands beside its text: `RadioGroup` and `CheckboxGroup` draw
 * their choices themselves. The page draws the group, with the role, the
 * name, and the error that the choices share.
 */
const META: Meta<typeof Choice> = {
  title: "Controls/Choice",
  component: Choice,
  parameters: {
    absentStates: {
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A choice has no read-only state; one that cannot change is shown as text.",
      review: NO_RESPONSE,
    },
  },
  args: {
    type: "radio",
    label: "Option 1 is right",
    isSelected: false,
    isDisabled: false,
    describedBy: undefined,
  },
};

export default META;

type Story = StoryObj<typeof Choice>;

/** A choice that is not chosen. */
export const Default: Story = {};

/** A choice with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="input">
      <Choice {...args} />
    </FocusFrame>
  ),
};

/** A choice chosen. */
export const Selected: Story = { args: { isSelected: true } };

/**
 * A choice whose label is announced and not shown, where what stands beside
 * it says what it is of.
 */
export const HiddenLabel: Story = { args: { isLabelHidden: true } };

/** A chosen choice that cannot be changed until it is possible. */
export const Disabled: Story = { args: { isSelected: true, isDisabled: true } };

/** A choice of a group that is refused, as a radio button is by its group. */
export const Invalid: Story = {
  render: (args) => (
    <div role="radiogroup" aria-label="Options" aria-invalid>
      <Choice {...args} />
    </div>
  ),
};

/** A choice in a page laid out from right to left. */
export const RightToLeft: Story = {
  args: { isSelected: true },
  render: (args) => (
    <RightToLeftFrame>
      <Choice {...args} />
    </RightToLeftFrame>
  ),
};
