/**
 * The button of an action that cannot be undone: its press names what the
 * action does and to what, and the action is carried out only on the second,
 * explicit choice (`specs/platform/staff-interface/actions` "Actions that
 * cannot be undone are confirmed"). What is asked stays as it was asked, and is
 * what is done, though the screen behind it is read again meanwhile.
 */
import { type ReactNode, useState } from "react";
import { flushSync } from "react-dom";

import {
  type Act,
  Button,
  type ButtonVariant,
  Dialog,
  type DialogProps,
} from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** What the dialog of an action says. */
export interface Confirmation {
  /** The action and its object, as a question. */
  readonly title: string;
  /** What the action does. */
  readonly consequences: ReactNode;
}

/**
 * The button of `label`, with the dialog its press opens. A button whose
 * next action needs no confirmation, as one that undoes the last does not,
 * is given none, and stays the same button, so that it keeps the focus.
 */
export function ConfirmedButton({
  label,
  name,
  variant = "secondary",
  isDisabled = false,
  confirmation,
  onConfirm,
}: {
  /** The action, which the button and the one that confirms both show. */
  readonly label: string;
  /** Its accessible name where it stands beside others of its label. */
  readonly name?: string;
  readonly variant?: ButtonVariant;
  readonly isDisabled?: boolean;
  /** What is asked, or what tells it as the button is pressed. */
  readonly confirmation?: Confirmation | (() => Confirmation | undefined);
  readonly onConfirm: Act;
}): ReactNode {
  const strings = useStrings();
  const [asked, setAsked] = useState<
    Confirmation & Pick<DialogProps, "confirmLabel" | "onConfirm">
  >();
  return (
    <>
      <Button
        variant={variant}
        isDisabled={isDisabled}
        {...(name === undefined ? {} : { label: name })}
        onPress={() => {
          const asking =
            typeof confirmation === "function" ? confirmation() : confirmation;
          if (asking === undefined) {
            onConfirm();
          } else {
            setAsked({ ...asking, confirmLabel: label, onConfirm });
          }
        }}
      >
        {label}
      </Button>
      {asked === undefined ? null : (
        <Dialog
          title={asked.title}
          confirmLabel={asked.confirmLabel}
          onConfirm={() => {
            // The focus is back where it was before the action starts.
            flushSync(() => setAsked(undefined));
            asked.onConfirm();
          }}
          cancelLabel={strings.cancel}
          onCancel={() => setAsked(undefined)}
        >
          {asked.consequences}
        </Dialog>
      )}
    </>
  );
}
