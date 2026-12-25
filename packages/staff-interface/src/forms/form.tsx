/**
 * The form of an operation: its refusal at its head, and the focus on the
 * first field refused, so that what to correct is read at once.
 */
import {
  type Dispatch,
  type ReactNode,
  type RefObject,
  type SetStateAction,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import type { Operation } from "../api/operation.ts";
import { type FieldRules, RefusalNotice } from "../api/refusal.tsx";
import type { Act } from "../components/index.ts";

/** Whether `one` and `other` hold the same JSON. */
function isSame(one: unknown, other: unknown): boolean {
  return JSON.stringify(one) === JSON.stringify(other);
}

/**
 * What puts `next` in a field once the request that sent `sent` from it is
 * answered: what was entered there meanwhile stays.
 */
export function onceSent<Value>(
  sent: Value,
  next: Value,
): (held: Value) => Value {
  return (held) => (Object.is(held, sent) ? next : held);
}

/**
 * A value a staff member enters over `held`, a value as the resource holds it,
 * read with the entity tag `tag`. It follows what is read until it is changed,
 * and again once what is read is the same. Once changed, it stays as entered,
 * and so does the tag of what it was entered over, which a change sends, until
 * the change is refused as `isStale`, after a colleague's: then it is entered
 * over what is read next (`specs/platform/staff-interface/actions` "An act is
 * on what was shown"). Gives the value, what sets it, and that tag.
 */
export function useEntered<Value>(
  held: Value,
  {
    tag,
    isStale = false,
  }: { readonly tag?: string | undefined; readonly isStale?: boolean } = {},
): readonly [Value, Dispatch<SetStateAction<Value>>, string | undefined] {
  const [entered, setEntered] = useState({ held, tag, value: held });
  let current = entered;
  if (!isSame(entered.held, held) || entered.tag !== tag) {
    if (isSame(entered.value, entered.held) || isSame(entered.value, held)) {
      current = { held, tag, value: held };
    } else if (isStale) {
      current = { held, tag, value: entered.value };
    }
    if (current !== entered) {
      setEntered(current);
    }
  }
  return [
    current.value,
    (value) => {
      setEntered((before) => ({
        ...before,
        value:
          typeof value === "function"
            ? (value as (before: Value) => Value)(before.value)
            : value,
      }));
    },
    current.tag,
  ];
}

/**
 * What takes the focus when it is refused: the control of a field shown
 * invalid, or a group of fields marked `data-refused`.
 */
const REFUSED =
  ":is(:is(input, select, textarea)[aria-invalid='true'], [role='radiogroup'][aria-invalid='true'] input, [data-invalid] button, [data-refused]):not([disabled])";

/** The class of a form of each layout. */
const LAYOUTS = {
  column: "staff-form",
  section: "staff-section",
} as const;

/**
 * Gives the focus to the first field refused of the element the result is
 * given to as `ref`, once `refusal` is shown, and brings the notice of one
 * that names no field into view.
 */
export function useRefusalFocus<Element extends HTMLElement>(
  refusal: object | undefined,
): RefObject<Element | null> {
  const fields = useRef<Element>(null);
  useEffect(() => {
    if (refusal !== undefined) {
      const refused = fields.current?.querySelector<HTMLElement>(REFUSED);
      if (refused == null) {
        fields.current
          ?.querySelector('[role="alert"]')
          ?.scrollIntoView({ block: "nearest" });
      } else {
        refused.focus();
      }
    }
  }, [refusal]);
  return fields;
}

/**
 * What takes an entry out of a list of a form with the button that had the
 * focus: the last button of the element the ref is given to, which adds an
 * entry, takes the focus once `remove` has been carried out.
 */
export function useRemoval<Element extends HTMLElement>(): readonly [
  RefObject<Element | null>,
  (remove: () => void) => void,
] {
  const list = useRef<Element>(null);
  const isRemoved = useRef(false);
  useLayoutEffect(() => {
    if (isRemoved.current) {
      isRemoved.current = false;
      [...(list.current?.querySelectorAll("button") ?? [])].at(-1)?.focus();
    }
  });
  return [
    list,
    (remove) => {
      isRemoved.current = true;
      remove();
    },
  ];
}

/** A form. */
export function Form({
  operation,
  missing,
  rules,
  layout = "column",
  isAlone = false,
  onSubmit,
  children,
}: {
  /** The operation the form starts. */
  readonly operation: Operation;
  /**
   * That a press found fields empty, which say so themselves: another object
   * for each such press, which takes the focus to the first of them.
   */
  readonly missing?: object | undefined;
  /** The rules its fields show when they are refused. */
  readonly rules?: FieldRules;
  /**
   * `column` for a form that is filled in from its first field to its last;
   * `section` for one of several groups of fields, each with a layout of
   * its own.
   */
  readonly layout?: keyof typeof LAYOUTS;
  /** Whether its head gives the rules, since no field shows its own. */
  readonly isAlone?: boolean;
  readonly onSubmit: Act;
  readonly children: ReactNode;
}): ReactNode {
  const { refusal } = operation;
  const form = useRefusalFocus<HTMLFormElement>(missing ?? refusal);
  return (
    <form
      ref={form}
      className={LAYOUTS[layout]}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <RefusalNotice
        refusal={refusal}
        isAlone={isAlone}
        {...(rules === undefined ? {} : { rules })}
      />
      {children}
    </form>
  );
}

/**
 * The fields of a form that are seldom filled in, shown once asked for, once
 * a refusal names one of them, or while what was entered waits in them.
 */
export function Details({
  label,
  value,
  isLacking = false,
  refusal,
  isFilled = false,
  layout = "column",
  onOpen,
  children,
}: {
  /** What they are. */
  readonly label: string;
  /** What they hold in a word, shown beside the label of a setting. */
  readonly value?: ReactNode;
  /** Whether the value says what they lack. */
  readonly isLacking?: boolean;
  /** What refused the form: another object each time. */
  readonly refusal: object | undefined;
  /** Whether they hold something as the form is shown, as one returned to. */
  readonly isFilled?: boolean;
  /** `section` for what is as wide as the screen, such as a list. */
  readonly layout?: keyof typeof LAYOUTS;
  /** Called once they are shown, for what loads no sooner. */
  readonly onOpen?: () => void;
  readonly children: ReactNode;
}): ReactNode {
  const [wasFilled] = useState(isFilled);
  const shown = useRef<HTMLDetailsElement>(null);
  // Runs before the form gives the focus to the first field refused, which
  // takes none while it is hidden.
  useLayoutEffect(() => {
    const { current: details } = shown;
    if (refusal !== undefined && details?.querySelector(REFUSED) != null) {
      details.open = true;
    }
  }, [refusal]);
  return (
    <details
      ref={shown}
      className={`staff-details${value === undefined ? "" : " staff-setting"}`}
      open={wasFilled}
      onToggle={(event) => {
        if (event.currentTarget.open) {
          onOpen?.();
        }
      }}
    >
      <summary>
        {label}
        {value === undefined ? null : (
          <span data-lacking={isLacking ? true : undefined}>{value}</span>
        )}
      </summary>
      <div className={LAYOUTS[layout]}>{children}</div>
    </details>
  );
}
