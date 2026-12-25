/**
 * The date and time field of the staff interface, and the one of a date alone:
 * a day, a month, and a year, with an hour and a minute, each a labelled field
 * of its own, as the date input of the GOV.UK Design System lays out a date. A
 * staff member enters the time their browser's time zone shows, and the field
 * gives the instant in UTC. A native date field writes a date as the browser's
 * language does, which may be another than the interface's, and 01/11 is two
 * dates.
 *
 * The value is one text, as that of any other field: empty while nothing is
 * entered, the instant or the date once the parts name one, and otherwise what
 * was entered, which a draft keeps, and which the API refuses at its field.
 */
import "./date-time-field.css";
import { type ReactNode, useState } from "react";

import { localTimeZone } from "../time/time-zone.ts";
import { instantOf, wallClockOf } from "../time/wall-clock.ts";
import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The parts of a date, in the order a field shows them. */
const DATE_PARTS = ["day", "month", "year"] as const;

/** The parts of a date and a time, in the order a field shows them. */
const TIME_PARTS = [...DATE_PARTS, "hour", "minute"] as const;

/** A part of the time a staff member enters. */
type Part = (typeof TIME_PARTS)[number];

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

/** What follows a date in the instant at which its day begins in UTC. */
const MIDNIGHT = "T00:00:00Z";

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
  const numberOf = (part: Part) => Number(entered[parts.indexOf(part)] ?? 0);
  const instant = entered.every((text) => /^\d+$/.test(text))
    ? instantOf(
        {
          year: numberOf("year"),
          month: numberOf("month"),
          day: numberOf("day"),
          hour: numberOf("hour"),
          minute: numberOf("minute"),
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
              maxLength={PART_CHARACTERS[part]}
              value={entered[index]}
              required={isRequired}
              aria-invalid={errorMessage === undefined ? undefined : true}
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

/** A date and time field, or one of a date. */
export function DateTimeField({
  isDateAlone = false,
  timeZone = localTimeZone(),
  value,
  onChange,
  ...field
}: PartsFieldProps & {
  /** Whether a date is entered, whose value is one, such as `2027-01-11`. */
  readonly isDateAlone?: boolean;
  /** The time zone a time is entered in; the browser's when omitted. */
  readonly timeZone?: string;
}): ReactNode {
  return isDateAlone ? (
    <PartsField
      {...field}
      parts={DATE_PARTS}
      timeZone="UTC"
      value={/^\d{4}-\d{2}-\d{2}$/.test(value) ? value + MIDNIGHT : value}
      onChange={(changed) => onChange(changed.replace(MIDNIGHT, ""))}
    />
  ) : (
    <PartsField
      {...field}
      parts={TIME_PARTS}
      timeZone={timeZone}
      value={value}
      onChange={onChange}
    />
  );
}
