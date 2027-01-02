/**
 * The button of an action that cannot be undone: its press names what the
 * action does and to what, and the action is carried out only on the second,
 * explicit choice (`specs/platform/staff-interface/actions` "Actions that
 * cannot be undone are confirmed"). What is asked stays as it was asked, and is
 * what is done, though the screen behind it is read again meanwhile. Where it
 * tells what somebody else may change, that is read once more as it is
 * confirmed ("What a confirmation told still holds").
 */
import { ignoreSecondPress } from "@provatia/tokens/presses";
import { type ReactNode, useRef, useState } from "react";
import { flushSync } from "react-dom";

import { Fetching } from "../api/reads.tsx";
import { type Refusal, RefusalNotice } from "../api/refusal.tsx";
import {
  type Act,
  Button,
  type ButtonVariant,
  Dialog,
  type DialogProps,
  Notice,
} from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** What the dialog of an action says. */
export interface Confirmation {
  /** The action and its object, as a question. */
  readonly title: string;
  /** What the action does. */
  readonly consequences: ReactNode;
  /** What the button that confirms says, where it is not what the button says. */
  readonly confirmLabel?: string;
  /** The action, where it is not the button's. */
  readonly onConfirm?: Act;
  /**
   * Reads once more what it tells, and resolves with what is to be asked
   * instead where that has changed, with `true` where it has not, and with
   * the refusal where it could not be read, which the dialog then says.
   */
  readonly readAgain?: () => Promise<Confirmation | Refusal | true>;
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
    Confirmation &
      Pick<DialogProps, "confirmLabel" | "onConfirm"> & {
        readonly hasChanged?: boolean;
      }
  >();
  /** The reading that the dialog awaits, which its closing gives up. */
  const reading = useRef<Promise<unknown>>(undefined);
  /** Whether that is awaited, or why it could not be read. */
  const [read, setRead] = useState<"awaited" | Refusal>();
  const close = () => {
    reading.current = undefined;
    setRead(undefined);
    setAsked(undefined);
  };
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
            setAsked({ confirmLabel: label, onConfirm, ...asking });
          }
        }}
      >
        {label}
      </Button>
      {asked === undefined ? null : (
        <Dialog
          title={asked.title}
          confirmLabel={asked.confirmLabel}
          onConfirm={async () => {
            if (reading.current !== undefined) {
              return;
            }
            if (asked.readAgain !== undefined) {
              const begun = asked.readAgain();
              reading.current = begun;
              setRead("awaited");
              const now = await begun;
              if (reading.current !== begun) {
                return;
              }
              reading.current = undefined;
              if (now !== true && "ok" in now) {
                setRead(now);
                return;
              }
              setRead(undefined);
              if (now !== true) {
                // The second of two presses would confirm what is not read.
                ignoreSecondPress();
                setAsked({ ...asked, ...now, hasChanged: true });
                return;
              }
            }
            // The focus is back where it was before the action starts.
            flushSync(close);
            asked.onConfirm();
          }}
          cancelLabel={strings.cancel}
          onCancel={close}
        >
          {asked.hasChanged === true ? (
            <Notice tone="error">{strings.changedSince}</Notice>
          ) : null}
          {asked.consequences}
          <Fetching isAwaited={read === "awaited"} text={strings.fetching} />
          <RefusalNotice refusal={read === "awaited" ? undefined : read} />
        </Dialog>
      )}
    </>
  );
}
