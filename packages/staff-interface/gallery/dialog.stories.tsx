import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";

import { Button } from "../src/components/button.tsx";
import { Dialog, type DialogProps } from "../src/components/dialog.tsx";
import { NO_RESPONSE, RightToLeftPage } from "./support.tsx";

/** Why the dialog has no story of a state of a field. */
const NO_VALUE =
  "A dialog holds no value of its own, only the answer its buttons give.";

/** The dialog of `props`, open, over the button that opens it again. */
function OpenedDialog(props: DialogProps): ReactNode {
  const [isOpen, setIsOpen] = useState(true);
  return (
    <>
      <Button
        onPress={() => {
          setIsOpen(true);
        }}
      >
        Release results
      </Button>
      {isOpen ? (
        <Dialog
          {...props}
          onConfirm={() => {
            setIsOpen(false);
          }}
          onCancel={() => {
            setIsOpen(false);
          }}
        />
      ) : null}
    </>
  );
}

/**
 * `Dialog` is a native modal dialog, with which a screen asks for the
 * confirmation of an action that cannot be undone. It names the action and
 * what it does, starts with the focus on the button that cancels, and keeps
 * the focus until it is answered: Escape cancels, and a press outside it
 * does nothing. It is open while it is rendered, and returns the focus to
 * the control that opened it.
 */
const META: Meta<typeof Dialog> = {
  title: "Controls/Dialog",
  component: Dialog,
  render: (args) => <OpenedDialog {...args} />,
  parameters: {
    // An open dialog covers its page, so the documentation shows each story
    // in a frame, which takes the light variant whatever the toolbar's.
    docs: { story: { inline: false, height: "320px" } },
    absentStates: {
      focused:
        "The dialog moves the focus to its button that cancels as it opens, as the Default story shows.",
      selected: NO_VALUE,
      disabled:
        "A dialog asks only for an action that is possible, so both its buttons act.",
      invalid: NO_VALUE,
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": NO_VALUE,
      review: NO_RESPONSE,
    },
  },
  args: {
    title: "Release the results of Algebra 1?",
    children:
      "29 entries are released, and 1 that awaits marking is not. A release cannot be withdrawn.",
    confirmLabel: "Release 29 results",
    cancelLabel: "Cancel",
  },
};

export default META;

type Story = StoryObj<typeof Dialog>;

/** The confirmation of a release, as it opens. */
export const Default: Story = {};

/** A dialog in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftPage>
      <OpenedDialog {...args} />
    </RightToLeftPage>
  ),
};
