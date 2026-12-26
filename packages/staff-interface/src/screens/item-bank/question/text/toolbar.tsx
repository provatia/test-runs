/**
 * The buttons of a text: one stop of the Tab key, within which the arrow
 * keys, Home, and End move, as the toolbar pattern of the ARIA Authoring
 * Practices Guide has it.
 */
import { type ReactNode, useLayoutEffect, useRef } from "react";

/** The buttons that stand in the toolbar itself, and not in what one opens. */
const BUTTONS = ":scope > button";

/** The buttons `children`, of the text that has the identifier `textId`. */
export function Toolbar({
  label,
  textId,
  first = 0,
  children,
}: {
  readonly label: string;
  readonly textId: string;
  /** Which of them, counted from 0, the Tab key reaches before another was. */
  readonly first?: number;
  readonly children: ReactNode;
}): ReactNode {
  const toolbar = useRef<HTMLDivElement>(null);
  const buttons = () => [
    ...(toolbar.current?.querySelectorAll<HTMLButtonElement>(BUTTONS) ?? []),
  ];
  const stopAt = (stop: Element | undefined) => {
    for (const button of buttons()) {
      button.tabIndex = button === stop ? 0 : -1;
    }
  };
  // A button that comes with another kind of question is a stop of its own.
  useLayoutEffect(() => {
    const all = buttons();
    if (all.filter(({ tabIndex }) => tabIndex === 0).length !== 1) {
      stopAt(all[first]);
    }
  });
  return (
    <div
      ref={toolbar}
      className="staff-text-toolbar"
      role="toolbar"
      aria-label={label}
      aria-controls={textId}
      onFocus={({ target }) => {
        if (target.parentElement === toolbar.current) {
          stopAt(target);
        }
      }}
      onKeyDown={(event) => {
        const all = buttons();
        const at = all.findIndex((button) => button === event.target);
        const next = {
          ArrowRight: (at + 1) % all.length,
          ArrowLeft: (at - 1 + all.length) % all.length,
          Home: 0,
          End: all.length - 1,
        }[event.key];
        if (at !== -1 && next !== undefined) {
          event.preventDefault();
          all[next]?.focus();
        }
      }}
    >
      {children}
    </div>
  );
}
