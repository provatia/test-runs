import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";

import { Button } from "../src/components/button.tsx";
import { OrderedRows } from "../src/components/ordered-list.tsx";
import { Row } from "../src/components/rows.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** The list of the stories: the questions of a section of a test. */
function Questions(): ReactNode {
  return (
    <OrderedRows
      label="Questions"
      rows={["Moons of Mars", "Larger moon"]}
      rowKey={(title) => title}
    >
      {(title) => (
        <Row
          title={title}
          actions={<Button label={`Exchange ${title}`}>Exchange</Button>}
        >
          {title === "Larger moon" ? undefined : "Choice, 1 point"}
        </Row>
      )}
    </OrderedRows>
  );
}

/** Why a list lacks the states of a control. */
const NO_CONTROL = "A list holds controls, and is none itself.";

/**
 * `OrderedRows` lists things whose order counts and stays, such as the
 * questions of a test that are exchanged in their places: each a `Row` after
 * its number. `OrderedList` is the one whose order is changed.
 */
const META: Meta<typeof OrderedRows> = {
  title: "Controls/Ordered rows",
  component: OrderedRows,
  parameters: {
    absentStates: {
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      invalid: NO_CONTROL,
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": NO_CONTROL,
      review: NO_RESPONSE,
    },
  },
  render: () => <Questions />,
};

export default META;

type Story = StoryObj<typeof OrderedRows>;

/** A row with a note, and one without. */
export const Default: Story = {};

/** A button of a row with the focus. */
export const Focused: Story = {
  render: () => (
    <FocusFrame selector="button">
      <Questions />
    </FocusFrame>
  ),
};

/** The list in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: () => (
    <RightToLeftFrame>
      <Questions />
    </RightToLeftFrame>
  ),
};

/** The list on a page as narrow as a phone, where the buttons go under. */
export const Narrow: Story = {
  render: () => (
    <div style={{ width: "20rem" }}>
      <Questions />
    </div>
  ),
};
