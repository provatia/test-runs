/**
 * The form of an operation: its refusal at its head, the focus on the first
 * field refused, so that what to correct is read at once, and at its end that
 * the operation is still under way.
 */
import {
  type Dispatch,
  type ReactNode,
  type RefObject,
  type SetStateAction,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { disputed, isSame, isStored, rebased } from "../api/merge-patch.ts";
import type { Operation } from "../api/operation.ts";
import { Fetching } from "../api/reads.tsx";
import { type FieldRules, RefusalNotice } from "../api/refusal.tsx";
import type { Act } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** A value entered over one that the resource holds. */
export interface Entered<Value> {
  /** The value as the resource held it when it was read last. */
  readonly held: Value;
  readonly value: Value;
  /** The JSON pointers of what was changed there meanwhile too. */
  readonly changed: readonly string[];
}

/**
 * `entered` over `held`, the value as the resource holds it now. It is what is
 * read until it is changed, and again once what is read is the same. Once
 * changed it stays as entered, and so does each member of an object by itself,
 * while the others follow what is read
 * (`specs/platform/staff-interface/actions` "A colleague's change first").
 */
export function followed<Value>(
  entered: Entered<Value>,
  held: Value,
): Entered<Value> {
  if (isSame(entered.held, held)) {
    return entered;
  }
  const value = rebased(entered.value, entered.held, held);
  return isStored(held, value)
    ? { held, value: held, changed: [] }
    : {
        held,
        value,
        changed: [
          ...entered.changed,
          ...disputed(entered.value, entered.held, held),
        ],
      };
}

/**
 * A value a staff member enters over `held`, a value as the resource holds it,
 * which it follows as {@link followed} has it. Gives the value, what sets it,
 * and the JSON pointers of what was changed there meanwhile too.
 */
function useRebased<Value>(
  held: Value,
): readonly [Value, Dispatch<SetStateAction<Value>>, readonly string[]] {
  const [entered, setEntered] = useState<Entered<Value>>({
    held,
    value: held,
    changed: [],
  });
  const current = followed(entered, held);
  if (current !== entered) {
    setEntered(current);
  }
  return [
    current.value,
    (given) => {
      setEntered((before) => ({
        ...before,
        value:
          typeof given === "function"
            ? (given as (before: Value) => Value)(before.value)
            : given,
      }));
    },
    current.changed,
  ];
}

/**
 * A value entered over `held`, as {@link useRebased} has it, with what its
 * field says while it would replace what was changed there meanwhile, in the
 * words of `shown`, or of the value itself where that is a text.
 */
export function useEntered<Value>(
  held: Value,
  shown?: (held: Value) => string,
): readonly [Value, Dispatch<SetStateAction<Value>>, string | undefined] {
  const { changedMeanwhile } = useStrings();
  const [value, setValue, changed] = useRebased(held);
  return [
    value,
    setValue,
    changed.length > 0 && !isStored(held, value)
      ? changedMeanwhile(
          shown?.(held) ?? (typeof held === "string" ? held : undefined),
        )
      : undefined,
  ];
}

/** Texts by the name of the field that each is entered in. */
type Texts = Readonly<Record<string, string>>;

/**
 * The texts of several fields entered over `held`, as {@link useRebased} has
 * them, with what each says while it would replace what was changed there
 * meanwhile, by its name.
 */
export function useEnteredTexts(
  held: Texts,
): readonly [
  Texts,
  Dispatch<SetStateAction<Texts>>,
  Readonly<Partial<Record<string, string>>>,
] {
  const { changedMeanwhile } = useStrings();
  const [texts, setTexts, changed] = useRebased(held);
  return [
    texts,
    setTexts,
    Object.fromEntries(
      changed
        .map((pointer) => pointer.slice(1))
        .filter((name) => !isStored(held[name], texts[name]))
        .map((name) => [name, changedMeanwhile(held[name] ?? "")]),
    ),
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
  useLayoutEffect(() => {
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

/**
 * Gives the focus to the first field of `form` that holds what does not count,
 * and opens what hides it; says whether there is one.
 */
function showUncounted(form: HTMLFormElement): boolean {
  const field = form.querySelector<HTMLElement>(
    "[data-uncounted] :is(input, button)",
  );
  field?.closest<HTMLElement>("[popover]")?.togglePopover(true);
  field?.closest("details")?.setAttribute("open", "");
  field?.focus();
  return field !== null;
}

/**
 * A form. It is not sent while a field marked `data-uncounted` in it holds
 * what does not count, since another value would be sent in its place.
 */
export function Form({
  operation,
  missing,
  rules,
  layout = "column",
  isAlone = false,
  underWay,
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
  /** What is said while the operation takes long, where that is known. */
  readonly underWay?: string;
  readonly onSubmit: Act;
  readonly children: ReactNode;
}): ReactNode {
  const strings = useStrings();
  const { refusal, isPending } = operation;
  const form = useRefusalFocus<HTMLFormElement>(missing ?? refusal);
  return (
    <form
      ref={form}
      className={LAYOUTS[layout]}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (!showUncounted(event.currentTarget)) {
          onSubmit();
        }
      }}
    >
      <RefusalNotice
        refusal={refusal}
        isAlone={isAlone}
        {...(rules === undefined ? {} : { rules })}
      />
      {children}
      <Fetching isAwaited={isPending} text={underWay ?? strings.underWay} />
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
  /** What they are, in words. */
  readonly label: ReactNode;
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
        {/* Each is one thing in the row, however many parts it has. */}
        <span>{label}</span>
        {value === undefined ? null : (
          <span data-lacking={isLacking ? true : undefined}>
            <span>{value}</span>
          </span>
        )}
      </summary>
      <div className={LAYOUTS[layout]}>{children}</div>
    </details>
  );
}
