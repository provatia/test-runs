/**
 * The date and time field of the staff interface, and the one of either alone:
 * a day, a month, and a year, with an hour and a minute, each a labelled field
 * of its own, as the date input of the GOV.UK Design System lays out a date. A
 * staff member enters the time their browser's time zone shows, and the field
 * gives the instant in UTC. A native date field writes a date as the browser's
 * language does, which may be another than the interface's, and 01/11 is two
 * dates.
 *
 * The value is one text, as that of any other field: empty while nothing is
 * entered, the instant, the date, or the time once the parts name one, the year
 * by its 4 digits, and otherwise what was entered, which a draft keeps, and
 * which the API refuses at its field.
 */
import "./date-time-field.css";
import { type ReactNode, useState } from "react";

import { localTimeZone } from "@provatia/player-components/time-zone";
import { instantOf, type WallClock, wallClockOf } from "../time/wall-clock.ts";
import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The parts of a date, in the order a field shows them. */
const DATE_PARTS = ["day", "month", "year"] as const;

/** The parts of a time of the day, in the order a field shows them. */
const CLOCK_PARTS = ["hour", "minute"] as const;

/** A part of the time a staff member enters. */
type Part = (typeof DATE_PARTS)[number] | (typeof CLOCK_PARTS)[number];

/** The characters each part is sized for. */
const PART_CHARACTERS: Readonly<Record<Part, number>> = {
  day: 2,
  month: 2,
  year: 4,
  hour: 2,
  minute: 2,
};

/** What parts what was entered in a value that names no time: no field holds it. */
const PARTED = "\n";

/**
 * Each of the two that a field takes alone: its parts, how it is written, and
 * what stands before and after it in the instant in UTC that the field reads
 * it as.
 */
const ALONE = {
  date: {
    parts: DATE_PARTS,
    written: /^\d{4}-\d{2}-\d{2}$/,
    before: "",
    after: "T00:00:00Z",
  },
  time: {
    parts: CLOCK_PARTS,
    written: /^\d{2}:\d{2}$/,
    before: "1970-01-01T",
    after: ":00Z",
  },
} as const;

/** What a field without some of the parts reads in their place. */
const UNASKED: WallClock = { year: 1970, month: 1, day: 1, hour: 0, minute: 0 };

/** What is entered in each of `parts` of a field whose value is `value`. */
function enteredOf(
  value: string,
  parts: readonly Part[],
  timeZone: string,
): readonly string[] {
  if (value === "" || value.includes(PARTED)) {
    const entered = value.split(PARTED);
    return parts.map((_, index) => entered[index] ?? "");
  }
  const clock = wallClockOf(value, timeZone);
  return parts.map((part) => String(clock[part]).padStart(2, "0"));
}

/** The value of a field in whose `parts` `entered` is entered. */
function valueOf(
  entered: readonly string[],
  parts: readonly Part[],
  timeZone: string,
): string {
  if (entered.every((text) => text === "")) {
    return "";
  }
  const isWhole = parts.every((part, index) =>
    (part === "year" ? /^\d{4}$/ : /^\d{1,2}$/).test(entered[index] ?? ""),
  );
  const instant = isWhole
    ? instantOf(
        {
          ...UNASKED,
          ...Object.fromEntries(
            parts.map((part, index) => [part, Number(entered[index])]),
          ),
        },
        timeZone,
      )
    : undefined;
  return instant ?? entered.join(PARTED);
}

/** The properties of a field for each of the parts of a time. */
interface PartsFieldProps {
  /** The label of the whole field, its accessible name. */
  readonly label: string;
  /** The label of each part, in the staff interface's locale. */
  readonly partLabels: Readonly<Record<Part, string>>;
  /**
   * The instant, in RFC 3339, or what was entered in its place. One that is
   * neither what is entered nor what was given before is shown.
   */
  readonly value: string;
  /** What a change does, given the value. */
  readonly onChange: (value: string) => void;
  /** What the field is for, shown under it. */
  readonly description?: string;
  /** Why the value is refused; the field is shown invalid while it is given. */
  readonly errorMessage?: string;
  /** Whether a value is required. */
  readonly isRequired?: boolean;
  /** Whether the field takes no value until it is possible. */
  readonly isDisabled?: boolean;
}

/** A field for each of `parts`, whose value is an instant. */
function PartsField({
  parts,
  timeZone,
  label,
  partLabels,
  value,
  onChange,
  description,
  errorMessage,
  isRequired = false,
  isDisabled = false,
}: PartsFieldProps & {
  readonly parts: readonly Part[];
  readonly timeZone: string;
}): ReactNode {
  const ids = useFieldIds();
  // A day entered as "1" stays so, though its value is that of "01".
  const [entered, setEntered] = useState(() =>
    enteredOf(value, parts, timeZone),
  );
  const [given, setGiven] = useState(value);
  if (value !== given) {
    setGiven(value);
    if (value !== valueOf(entered, parts, timeZone)) {
      setEntered(enteredOf(value, parts, timeZone));
    }
  }
  return (
    <fieldset
      className="provatia-field"
      disabled={isDisabled}
      aria-describedby={describedBy(ids, description, errorMessage)}
    >
      <legend className="provatia-field-label">{label}</legend>
      <div className="provatia-date-time-parts">
        {parts.map((part, index) => (
          <div key={part} className="provatia-date-time-part">
            <label
              className="provatia-field-description"
              htmlFor={`${ids.control}-${part}`}
            >
              {partLabels[part]}
            </label>
            <input
              id={`${ids.control}-${part}`}
              className="provatia-field-control"
              type="text"
              inputMode="numeric"
              size={PART_CHARACTERS[part]}
              value={entered[index]}
              aria-required={isRequired}
              aria-invalid={errorMessage === undefined ? undefined : true}
              // Typed over once it is pressed, as once the Tab key reaches it.
              onClick={(event) => event.currentTarget.select()}
              onChange={(event) => {
                const changed = entered.with(index, event.target.value);
                setEntered(changed);
                onChange(valueOf(changed, parts, timeZone));
              }}
            />
          </div>
        ))}
      </div>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </fieldset>
  );
}

/** A date and time field, or one of either alone. */
export function DateTimeField({
  alone,
  timeZone = localTimeZone(),
  value,
  onChange,
  ...field
}: PartsFieldProps & {
  /**
   * Which of the two is entered alone, whose value is one, such as
   * `2027-01-11` or `08:30`.
   */
  readonly alone?: keyof typeof ALONE;
  /** The time zone a time is entered in; the browser's when omitted. */
  readonly timeZone?: string;
}): ReactNode {
  if (alone === undefined) {
    return (
      <PartsField
        {...field}
        parts={[...DATE_PARTS, ...CLOCK_PARTS]}
        timeZone={timeZone}
        value={value}
        onChange={onChange}
      />
    );
  }
  const { parts, written, before, after } = ALONE[alone];
  return (
    <PartsField
      {...field}
      parts={parts}
      timeZone="UTC"
      value={written.test(value) ? before + value + after : value}
      onChange={(changed) =>
        onChange(changed.replace(before, "").replace(after, ""))
      }
    />
  );
}
