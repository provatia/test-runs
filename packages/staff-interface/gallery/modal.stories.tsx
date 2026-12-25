import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";

import { Button } from "../src/components/button.tsx";
import { Modal, type ModalProps } from "../src/components/dialog.tsx";
import { NO_RESPONSE, RightToLeftPage } from "./support.tsx";

/** Why the modal has no story of a state of a field. */
const NO_VALUE = "A modal holds no value of its own.";

/** The modal of `props`, open, over the button that opens it again. */
function OpenedModal(props: ModalProps): ReactNode {
  const [isOpen, setIsOpen] = useState(true);
  const close = () => {
    setIsOpen(false);
  };
  return (
    <>
      <Button
        onPress={() => {
          setIsOpen(true);
        }}
      >
        Preview
      </Button>
      {isOpen ? (
        <Modal {...props} onCancel={close}>
          <div className="provatia-dialog-actions">
            <Button onPress={close}>Back to the test</Button>
          </div>
          {props.children}
        </Modal>
      ) : null}
    </>
  );
}

/**
 * `Modal` is a native modal dialog that shows something over a screen, which
 * stays as it is, such as the preview of a question over a test that is being
 * assembled. It starts with the focus on its title, and Escape closes it. It
 * is open while it is rendered, and returns the focus to the control that
 * opened it. `Dialog` is the one that asks for a confirmation.
 */
const META: Meta<typeof Modal> = {
  title: "Controls/Modal",
  component: Modal,
  render: (args) => <OpenedModal {...args} />,
  parameters: {
    // An open dialog covers its page, so the documentation shows each story
    // in a frame, which takes the light variant whatever the toolbar's.
    docs: { story: { inline: false, height: "320px" } },
    absentStates: {
      focused:
        "The modal moves the focus to its title as it opens, as the Default story shows.",
      selected: NO_VALUE,
      disabled: "A modal that cannot be opened is not shown.",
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
    title: "Preview of Which planet is red?",
    children: <p>This is what a candidate sees. Nothing you answer is kept.</p>,
  },
};

export default META;

type Story = StoryObj<typeof Modal>;

/** The modal as it opens. */
export const Default: Story = {};

/** A modal in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftPage>
      <OpenedModal {...args} />
    </RightToLeftPage>
  ),
};
