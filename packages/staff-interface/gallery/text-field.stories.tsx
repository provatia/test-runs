import type { Meta, StoryObj } from "@storybook/react-vite";

import { TextField } from "../src/components/text-field.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `TextField` is a native text field, with its label, a description under
 * it, and the error that shows it invalid. It reports only the error it is
 * given, never a message of the browser's, which is not in the staff
 * interface's locale.
 */
const META: Meta<typeof TextField> = {
  title: "Controls/Text field",
  component: TextField,
  parameters: {
    absentStates: {
      selected: "A text field holds the text typed, and no selection.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A text field has no read-only state; a value that cannot change is shown as text.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Reference",
    description: "As the registration system writes it, such as 2027-0042.",
  },
};

export default META;

type Story = StoryObj<typeof TextField>;

/** An empty field. */
export const Default: Story = {};

/** A field with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="input">
      <TextField {...args} />
    </FocusFrame>
  ),
};

/** A field that takes no value until it is possible. */
export const Disabled: Story = { args: { isDisabled: true } };

/** A field whose value is refused, with the reason. */
export const Invalid: Story = {
  args: {
    value: "2027-0042",
    errorMessage: "Another candidate record has this reference.",
  },
};

/** A field whose text may have several lines, and grows on demand. */
export const Lines: Story = {
  args: {
    label: "What happened",
    description: "Say what you saw, not what you suppose.",
    lines: 3,
    value: "Mobile telephone on the desk.\nTaken away at 9.40.",
  },
};

/** A field in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <TextField {...args} />
    </RightToLeftFrame>
  ),
};
