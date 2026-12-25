import type { Meta, StoryObj } from "@storybook/react-vite";

import { CopyField } from "../src/components/copy-field.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `CopyField` shows a value to hand on, such as a link or a secret, whole
 * and on as many lines as it needs, with a button that copies it and says,
 * as a status, whether it did. Where the browser does not let the page
 * copy, the value is selected for the staff member to copy.
 */
const META: Meta<typeof CopyField> = {
  title: "Controls/Copy field",
  component: CopyField,
  parameters: {
    absentStates: {
      selected: "A copy field holds a value to copy, and no selection.",
      disabled: "A copy field is shown only once it has its value.",
      invalid: "A copy field takes no value to refuse.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A copy field is never anything else, as the Default story shows.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Invitation link",
    value:
      "https://exams.example/invitation#org_01m92pkxq2ebc9va3d6mefk9v4_5f1e8a04b2c94d17a6e3c0b8d9f27e415f1e8a04b2c94d17a6e3c0b8d9f27e41",
    copyLabel: "Copy the link",
    copiedText: "Copied",
    notCopiedText: "Not copied. The link is selected: copy it.",
    description: "The link is not shown again.",
  },
};

export default META;

type Story = StoryObj<typeof CopyField>;

/** A link to hand on. */
export const Default: Story = {};

/** The button that copies with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="button">
      <CopyField {...args} />
    </FocusFrame>
  ),
};

/** A field in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <CopyField {...args} />
    </RightToLeftFrame>
  ),
};
