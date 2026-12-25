import type { Meta, StoryObj } from "@storybook/react-vite";

import { FileField } from "../src/components/file-field.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/**
 * `FileField` is a button that opens the browser's file chooser, with the
 * name of the file chosen beside it, which the button's description
 * announces.
 */
const META: Meta<typeof FileField> = {
  title: "Controls/File field",
  component: FileField,
  parameters: {
    absentStates: {
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A file field has no read-only state; a file that cannot change is shown by its name.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Choose a package",
    emptyText: "No package chosen",
    acceptedFileTypes: [".zip"],
    description: "A QTI 3 content package, of at most 128 MiB.",
  },
};

export default META;

type Story = StoryObj<typeof FileField>;

/** No file chosen. */
export const Default: Story = {};

/** The field's button with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="button">
      <FileField {...args} />
    </FocusFrame>
  ),
};

/** A file chosen. */
export const Selected: Story = { args: { fileName: "algebra-1.zip" } };

/** A field that takes no file until it is possible. */
export const Disabled: Story = { args: { isDisabled: true } };

/** A file refused, with the reason. */
export const Invalid: Story = {
  args: {
    fileName: "algebra-1.zip",
    errorMessage: "The package has no manifest, imsmanifest.xml.",
  },
};

/** A field in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <FileField {...args} />
    </RightToLeftFrame>
  ),
};
