/**
 * The dialogs of the staff interface: native modal `dialog`s, which leave the
 * rest of the page inert until they are closed, and return the focus to the
 * control that opened them. A press outside one does nothing, nor does the
 * second of two presses that opened it, which falls where the dialog has come
 * to stand.
 */
import { moveFocus } from "@provatia/tokens/presses";
import { type ReactNode, useId, useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";

import type { Act } from "./act.ts";
import { Button } from "./button.tsx";
import { isMeant } from "./meant.ts";

/** The properties of a modal, which is open while it is rendered. */
export interface ModalProps {
  /** Its accessible name. */
  readonly title: string;
  /**
   * What is asked of the reader, which a screen reader announces as it opens;
   * the focus then starts on the last button. Without it, it starts on the
   * title.
   */
  readonly question?: ReactNode;
  readonly children: ReactNode;
  /** What a press of the Escape key does. */
  readonly onCancel: () => void;
}

/** A modal dialog that holds `children`. */
export function Modal({
  title,
  question,
  children,
  onCancel,
}: ModalProps): ReactNode {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const openedAt = useRef(0);
  const isAlert = question !== undefined;
  useLayoutEffect(() => {
    const shown = dialog.current;
    openedAt.current = Date.now();
    moveFocus(() => {
      shown?.showModal();
      // The focus starts on the answer that changes nothing, as the ARIA
      // Authoring Practices Guide advises for a step that is not easily
      // reversed.
      shown
        ?.querySelector<HTMLElement>(isAlert ? "button:last-of-type" : "h2")
        ?.focus();
    });
    return () => {
      // The browser returns the focus as the dialog closes, and not as it
      // is taken from the page.
      moveFocus(() => shown?.close());
    };
  }, [isAlert]);
  // At the end of the page, since a dialog within a popover is hidden as the
  // popover closes.
  return createPortal(
    <dialog
      ref={dialog}
      className="provatia-floating provatia-dialog"
      role={isAlert ? "alertdialog" : undefined}
      aria-labelledby={`${id}-title`}
      aria-describedby={isAlert ? `${id}-question` : undefined}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
      onClickCapture={(event) => {
        if (!isMeant(event, openedAt.current)) {
          event.stopPropagation();
        }
      }}
    >
      <h2 id={`${id}-title`} className="provatia-dialog-title" tabIndex={-1}>
        {title}
      </h2>
      {isAlert ? <div id={`${id}-question`}>{question}</div> : null}
      {children}
    </dialog>,
    document.body,
  );
}

/** The properties of a dialog, which is open while it is rendered. */
export interface DialogProps {
  /** What is confirmed and of what, the dialog's accessible name. */
  readonly title: string;
  /** What the operation does, which a screen reader announces as it opens. */
  readonly children: ReactNode;
  /** What the button that confirms shows: the operation, as a verb. */
  readonly confirmLabel: string;
  /** What the confirmation does. */
  readonly onConfirm: Act;
  /** What the button that cancels shows. */
  readonly cancelLabel: string;
  /** What a press of that button or of the Escape key does. */
  readonly onCancel: () => void;
}

/** A dialog that asks for a confirmation. */
export function Dialog({
  title,
  children,
  confirmLabel,
  onConfirm,
  cancelLabel,
  onCancel,
}: DialogProps): ReactNode {
  return (
    <Modal title={title} question={children} onCancel={onCancel}>
      <div className="provatia-dialog-actions">
        <Button variant="primary" onPress={onConfirm}>
          {confirmLabel}
        </Button>
        <Button onPress={onCancel}>{cancelLabel}</Button>
      </div>
    </Modal>
  );
}
