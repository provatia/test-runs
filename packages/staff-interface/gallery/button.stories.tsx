import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "../src/components/button.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `Button` is a native button. A screen's operation is its `primary` one,
 * what is seldom used its `text` ones, and every other is `secondary`. A
 * disabled button does nothing until its operation is possible. One that a
 * key presses too shows the key, and one that stays pressed shows that it is.
 */
const META: Meta<typeof Button> = {
  title: "Controls/Button",
  component: Button,
  parameters: {
    absentStates: {
      invalid: "A button holds no value to refuse.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": "A button holds no value to show without changing it.",
      review: NO_RESPONSE,
    },
  },
  args: { children: "Import package" },
};

export default META;

type Story = StoryObj<typeof Button>;

/** A secondary button. */
export const Default: Story = {};

/** The button of the operation a screen is for. */
export const Primary: Story = {
  args: { variant: "primary", children: "Publish" },
};

/** The button of an operation that is seldom used. */
export const Text: Story = {
  args: { variant: "text", children: "Admit all three" },
};

/** A button that a key presses too. */
export const WithShortcut: Story = {
  args: { variant: "primary", shortcut: "Enter", children: "Record 3" },
};

/** A button that stays pressed, beside one that is not. */
export const Selected: Story = {
  render: () => (
    <>
      <Button isPressed>Writing 24</Button>{" "}
      <Button isPressed={false}>Finished 3</Button>
    </>
  ),
};

/** A button with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="button">
      <Button {...args} />
    </FocusFrame>
  ),
};

/**
 * A button whose operation the screen does not allow, as an import while
 * no package is chosen.
 */
export const Disabled: Story = { args: { isDisabled: true } };

/** A button in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Button {...args} />
    </RightToLeftFrame>
  ),
};
