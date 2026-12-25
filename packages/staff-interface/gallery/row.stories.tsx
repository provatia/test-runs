import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "../src/components/button.tsx";
import { Highlight } from "../src/components/highlight.tsx";
import { Portrait } from "../src/components/portrait.tsx";
import { Row } from "../src/components/rows.tsx";
import { FACE, FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** Why a row lacks the states of a control. */
const NO_CONTROL = "A row holds controls, and is none itself.";

/**
 * `Row` is a thing in `Rows`: what it is called, what is to be known of it,
 * a value at its end, and what is done with it.
 */
const META: Meta<typeof Row> = {
  title: "Controls/Row",
  component: Row,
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
  args: {
    title: <a href="#examination">Mathematics, Year 12 A</a>,
    children: "Open until 11:00.",
    actions: <Button>Watch over it</Button>,
  },
  render: (args) => (
    <ul className="provatia-rows" aria-label="Examinations">
      <Row {...args} />
    </ul>
  ),
};

export default META;

type Story = StoryObj<typeof Row>;

/** What a thing is, what is to be known of it, and what is done with it. */
export const Default: Story = {};

/** A row that needs someone now. */
export const Highlighted: Story = {
  args: {
    children: (
      <>
        Open until 11:00. <Highlight>4 waiting</Highlight>
      </>
    ),
    actions: <Button variant="primary">Watch over it</Button>,
  },
};

/** A candidate who waits, beside their photo. */
export const WithPortrait: Story = {
  args: {
    figure: (
      <Portrait
        src={FACE}
        alt="Candidate's photo"
        missingText="No photo held"
      />
    ),
    title: <a href="#entry">Ani Wulandari</a>,
    children: "2027-0041, just came",
    actions: (
      <>
        <Button>Refuse</Button>
        <Button variant="primary">Admit</Button>
      </>
    ),
  },
};

/**
 * The same on a page as narrow as a phone, as an invigilator holds: the
 * buttons stand under the text, beside the photo.
 */
export const WithPortraitNarrow: Story = {
  ...WithPortrait,
  render: (args) => (
    <div style={{ width: "20rem" }}>
      <ul className="provatia-rows" aria-label="Candidates">
        <Row {...args} />
      </ul>
    </div>
  ),
};

/** A row with a value at its end. */
export const WithValue: Story = {
  args: {
    title: <a href="#result">Ani Wulandari</a>,
    children: "2027-0041",
    value: "17 of 20",
    actions: undefined,
  },
};

/** The link of a row with the focus. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="a">
      <ul className="provatia-rows" aria-label="Examinations">
        <Row {...args} />
      </ul>
    </FocusFrame>
  ),
};

/** A row in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <ul className="provatia-rows" aria-label="Examinations">
        <Row {...args} />
      </ul>
    </RightToLeftFrame>
  ),
};
