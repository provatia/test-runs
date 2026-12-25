import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";

import { Button } from "../src/components/button.tsx";
import { Row, Rows } from "../src/components/rows.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** Who the stories list, with where each stands. */
const CANDIDATES = [
  { name: "Ani Wulandari", note: "2027-0041, waiting 4 minutes", left: "" },
  { name: "Budi Santoso", note: "2027-0042, 3 of 8 answered", left: "0:42:10" },
  { name: "Citra Lestari", note: "2027-0043", left: "" },
];

/** The list of the stories. */
function Candidates(): ReactNode {
  return (
    <Rows label="Candidates" rows={CANDIDATES} rowKey={({ name }) => name}>
      {({ name, note, left }) => (
        <Row
          title={<a href="#candidate">{name}</a>}
          {...(left === "" ? {} : { value: left })}
          {...(note.includes("waiting")
            ? {
                actions: (
                  <>
                    <Button label={`Refuse ${name}`}>Refuse</Button>
                    <Button variant="primary" label={`Admit ${name}`}>
                      Admit
                    </Button>
                  </>
                ),
              }
            : {})}
        >
          {note}
        </Row>
      )}
    </Rows>
  );
}

/** Why a list lacks the states of a control. */
const NO_CONTROL = "A list holds controls, and is none itself.";

/**
 * `Rows` lists things, each a `Row`: what it is called, what is to be known
 * of it, a value at its end, and the buttons of what is done with it, which
 * stand under the rest on a narrow page. A title that is a link is followed
 * by a press anywhere on its row but on a button.
 */
const META: Meta<typeof Rows> = {
  title: "Controls/Rows",
  component: Rows,
  parameters: {
    absentStates: {
      selected: "A row that is chosen holds a checkbox, which says so.",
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
  render: () => <Candidates />,
};

export default META;

type Story = StoryObj<typeof Rows>;

/** A row with buttons, one with a value, and one with neither. */
export const Default: Story = {};

/** A row whose link has the focus. */
export const Focused: Story = {
  render: () => (
    <FocusFrame selector="a">
      <Candidates />
    </FocusFrame>
  ),
};

/** The list in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: () => (
    <RightToLeftFrame>
      <Candidates />
    </RightToLeftFrame>
  ),
};

/** The list on a page as narrow as a phone, where the buttons are wide. */
export const Narrow: Story = {
  render: () => (
    <div style={{ width: "20rem" }}>
      <Candidates />
    </div>
  ),
};
