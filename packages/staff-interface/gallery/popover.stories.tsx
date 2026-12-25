import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useEffect, useRef } from "react";

import { Button } from "../src/components/button.tsx";
import { Popover } from "../src/components/popover.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** Shows `children` with its popover open, once it is rendered. */
function OpenFrame({ children }: { readonly children: ReactNode }): ReactNode {
  const frame = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // A press tells the popover which button to stand beside.
    frame.current?.querySelector("button")?.click();
  }, []);
  return (
    <div ref={frame} style={{ minHeight: "10rem" }}>
      {children}
    </div>
  );
}

/**
 * `Popover` is a button and what it opens over the page: a choice of a few
 * things, or what is seldom done. It is a native popover, which Escape or a
 * press beside it closes, with the focus back on its button; a press of a
 * button in it closes it too. A blank of a sentence looks like a word to
 * fill in, and is highlighted while nothing is chosen for it.
 */
const META: Meta<typeof Popover> = {
  title: "Controls/Popover",
  component: Popover,
  parameters: {
    absentStates: {
      selected: "What is chosen is the text of its button, or a screen's.",
      disabled: "A popover with nothing to offer is not shown.",
      invalid: "The form a blank stands in says what is to be chosen.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": "A button holds no value to show without changing it.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "More",
    look: "text",
    children: (
      <>
        <Button variant="text">Download as CSV</Button>
        <Button variant="text">Rescore with a corrected question</Button>
      </>
    ),
  },
};

export default META;

type Story = StoryObj<typeof Popover>;

/** The button of what is seldom done, closed. */
export const Default: Story = {};

/** The same, open. */
export const Open: Story = {
  render: (args) => (
    <OpenFrame>
      <Popover {...args} />
    </OpenFrame>
  ),
};

/** The button with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="button">
      <Popover {...args} />
    </FocusFrame>
  ),
};

/** The blanks of a sentence: one to fill in, and one filled in. */
export const Blank: Story = {
  render: ({ children }) => (
    <p>
      Give{" "}
      <Popover look="open" label="which test">
        {children}
      </Popover>{" "}
      to{" "}
      <Popover look="blank" label="Year 12 A">
        {children}
      </Popover>
      .
    </p>
  ),
};

/** The popover open in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <OpenFrame>
        <Popover {...args} />
      </OpenFrame>
    </RightToLeftFrame>
  ),
};
