import type { Meta, StoryObj } from "@storybook/react-vite";

import { Pagination } from "../src/components/pagination.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** What a press does in the stories, whose page does not change. */
const STAY = () => undefined;

/**
 * `Pagination` moves through the pages of a list, whose API gives a cursor
 * to the next page and no count of pages. The place of the page is a
 * status, which a screen reader announces when it changes, and the button
 * pressed keeps the focus, on the last page too.
 */
const META: Meta<typeof Pagination> = {
  title: "Controls/Pagination",
  component: Pagination,
  parameters: {
    absentStates: {
      selected:
        "A pagination shows the place of one page, and no list of pages to choose from.",
      invalid: "A pagination holds no value to refuse.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": "A pagination holds no value to show without changing it.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Pages of entries",
    pageText: "Page 2",
    previousLabel: "Previous",
    onPrevious: STAY,
    nextLabel: "Next",
    onNext: STAY,
  },
};

export default META;

type Story = StoryObj<typeof Pagination>;

/** A page between two others. */
export const Default: Story = {};

/** The button to the previous page with the focus. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="button">
      <Pagination {...args} />
    </FocusFrame>
  ),
};

/** The only page of a list, whose buttons lead nowhere. */
export const Disabled: Story = {
  render: ({ label, previousLabel, nextLabel }) => (
    <Pagination
      label={label}
      pageText="Page 1"
      previousLabel={previousLabel}
      nextLabel={nextLabel}
    />
  ),
};

/** A pagination in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Pagination {...args} />
    </RightToLeftFrame>
  ),
};
