import type { Meta, StoryObj } from "@storybook/react-vite";

import { Checkbox } from "../src/components/checkbox.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `Checkbox` is a native checkbox: a choice of its own, which the space key
 * or a press of its box or its label checks and clears. A description and
 * the error that shows it invalid are announced with it.
 */
const META: Meta<typeof Checkbox> = {
  title: "Controls/Checkbox",
  component: Checkbox,
  parameters: {
    absentStates: {
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A checkbox has no read-only state; a choice that cannot change is shown as text.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Marker",
    isSelected: false,
    description: "Marks responses, and sees no candidate's name.",
  },
};

export default META;

type Story = StoryObj<typeof Checkbox>;

/** A checkbox that is not checked. */
export const Default: Story = {};

/** A checkbox with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="input">
      <Checkbox {...args} />
    </FocusFrame>
  ),
};

/** A checkbox checked. */
export const Selected: Story = { args: { isSelected: true } };

/**
 * A checkbox whose label is announced and not shown, for a cell of a table,
 * whose row says what it is of.
 */
export const HiddenLabel: Story = {
  render: () => (
    <Checkbox label="Select: Moons" isLabelHidden isSelected={false} />
  ),
};

/** A checked checkbox that takes no choice until it is possible. */
export const Disabled: Story = {
  args: { isSelected: true, isDisabled: true },
};

/** A checkbox whose choice is refused, with the reason. */
export const Invalid: Story = {
  args: { errorMessage: "A staff member has one role at least." },
};

/** A checkbox in a page laid out from right to left. */
export const RightToLeft: Story = {
  args: { isSelected: true },
  render: (args) => (
    <RightToLeftFrame>
      <Checkbox {...args} />
    </RightToLeftFrame>
  ),
};
