import type { Meta, StoryObj } from "@storybook/react-vite";

import { Select } from "../src/components/select.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** The choices of the stories: what an examination's candidates read. */
const OPTIONS = [
  { value: "nothing", label: "Nothing" },
  { value: "score", label: "Their score" },
  { value: "score_and_responses", label: "Their score and responses" },
];

/**
 * `Select` is a native `select`, which the browser opens with keys and
 * a screen reader announces with no string of its own.
 */
const META: Meta<typeof Select> = {
  title: "Controls/Select",
  component: Select,
  parameters: {
    absentStates: {
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "A select has no read-only state; a choice that cannot change is shown as text.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "What candidates read after the release",
    options: OPTIONS,
    value: "nothing",
  },
};

export default META;

type Story = StoryObj<typeof Select>;

/** The first choice chosen. */
export const Default: Story = {};

/** A select with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="select">
      <Select {...args} />
    </FocusFrame>
  ),
};

/** Another choice chosen. */
export const Selected: Story = { args: { value: "score" } };

/** A select that takes no choice until it is possible. */
export const Disabled: Story = { args: { isDisabled: true } };

/** A select whose choice is refused, with the reason. */
export const Invalid: Story = {
  args: {
    value: "score_and_responses",
    errorMessage: "Choose what candidates read after the release.",
  },
};

/**
 * A select whose label is announced and not shown, for an entry of a list,
 * which says what it is of.
 */
export const HiddenLabel: Story = { args: { isLabelHidden: true } };

/** A select in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Select {...args} />
    </RightToLeftFrame>
  ),
};
