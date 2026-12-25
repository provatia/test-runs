import type { Meta, StoryObj } from "@storybook/react-vite";

import { ButtonLink } from "../src/components/button-link.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `ButtonLink` is a native link that looks like a button, and leads to the
 * screen on which an operation is carried out. The link to the operation a
 * screen is for is its `primary` one; every other is `secondary`. Enter
 * follows it, as it follows any link; a `Button` acts where it is.
 */
const META: Meta<typeof ButtonLink> = {
  title: "Controls/Button link",
  component: ButtonLink,
  parameters: {
    absentStates: {
      selected: "A link leads elsewhere when pressed, and holds no selection.",
      disabled:
        "A link to a screen the staff member may not open is not shown.",
      invalid: "A link holds no value to refuse.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": "A link holds no value to show without changing it.",
      review: NO_RESPONSE,
    },
  },
  args: { children: "Import from a file", href: "#import" },
};

export default META;

type Story = StoryObj<typeof ButtonLink>;

/** A secondary link. */
export const Default: Story = {};

/** The link to the operation a screen is for. */
export const Primary: Story = {
  args: { variant: "primary", children: "Register a candidate" },
};

/** A link with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="a">
      <ButtonLink {...args} />
    </FocusFrame>
  ),
};

/** A link in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <ButtonLink {...args} />
    </RightToLeftFrame>
  ),
};
