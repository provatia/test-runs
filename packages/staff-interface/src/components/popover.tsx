/**
 * What a button of the staff interface opens over the page: a choice of a
 * few things, or what is seldom done with a thing. It is a native popover,
 * which a press outside it or the Escape key closes, and which then gives
 * the focus back to its button. A press of a button or a link in it closes
 * it too, before what the press does, but for what stands in an element
 * marked `data-stays-open`, which has something to say where it is.
 */
import "./popover.css";
import { moveFocus } from "@provatia/tokens/presses";
import { type ReactNode, useId, useRef, useState } from "react";

/** The properties of a popover. */
export interface PopoverProps {
  /** What the button that opens it shows. */
  readonly label: ReactNode;
  /** The button's accessible name, when it is another than `label`. */
  readonly name?: string;
  /**
   * How the button looks: as a button of its kind does, or as a `blank` of
   * a sentence, an `open` one while nothing is chosen for it.
   */
  readonly look?: "text" | "secondary" | "blank" | "open";
  /**
   * Whether a button in it does at once what no other takes back, such as
   * giving time: the second Enter of two that opened it presses none then.
   */
  readonly isFinal?: boolean;
  /** What it holds: buttons, links, or fields. */
  readonly children: ReactNode;
}

/** A button with the popover it opens. */
export function Popover({
  label,
  name,
  look = "secondary",
  isFinal = false,
  children,
}: PopoverProps): ReactNode {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const popover = useRef<HTMLDivElement>(null);
  // What it holds is rendered once it is first opened, and stays, with a
  // dialog that a button in it opens as it closes.
  const [wasOpened, setWasOpened] = useState(false);
  const isBlank = look === "blank" || look === "open";
  return (
    <>
      <button
        ref={button}
        className={isBlank ? "provatia-blank" : "provatia-button"}
        {...(isBlank ? { "data-open": look === "open" } : {})}
        {...(isBlank ? {} : { "data-variant": look })}
        type="button"
        aria-label={name}
        popoverTarget={id}
      >
        {label}
      </button>
      <div
        ref={popover}
        id={id}
        popover="auto"
        className="provatia-floating provatia-popover"
        onClick={(event) => {
          if (
            event.target instanceof Element &&
            event.target.closest("a, button") !== null &&
            event.target.closest("[data-stays-open]") === null
          ) {
            popover.current?.hidePopover();
          }
        }}
        onKeyDown={(event) => {
          // What is entered is taken as it is typed, so Enter ends it, and
          // does not submit the form the popover stands in.
          if (
            event.key === "Enter" &&
            !event.defaultPrevented &&
            event.target instanceof HTMLInputElement &&
            !event.currentTarget.contains(event.target.form)
          ) {
            event.preventDefault();
            popover.current?.hidePopover();
          }
        }}
        onBeforeToggle={() => {
          setWasOpened(true);
        }}
        onToggle={(event) => {
          // The event comes some time after the popover has opened: whoever has
          // gone on in it, or elsewhere, by then keeps the focus.
          if (
            event.newState === "open" &&
            [button.current, document.body].some(
              (each) => each === document.activeElement,
            )
          ) {
            const focusFirst = () => {
              popover.current
                ?.querySelector<HTMLElement>(
                  "[aria-current='true'], a, button, input, select",
                )
                ?.focus();
            };
            if (isFinal) {
              moveFocus(focusFirst);
            } else {
              focusFirst();
            }
          }
        }}
      >
        {wasOpened ? children : null}
      </div>
    </>
  );
}
