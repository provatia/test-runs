/**
 * A date and time field of the staff interface: a day, a month, a year, an
 * hour, and a minute, each a labelled field of its own, as the date input of
 * the GOV.UK Design System lays out a date. A staff member enters the time
 * their browser's time zone shows, and the field gives the instant in UTC. A
 * native date field writes a date as the browser's language does, which may be
 * another than the interface's, and 01/11 is two dates.
 */
import "./date-time-field.css";
import { type ReactNode, useState } from "react";

import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";
import { localTimeZone } from "./time-zone.ts";
import { instantOf, wallClockOf } from "./wall-clock.ts";

/** A part of the time a staff member enters. */
type Part = "day" | "month" | "year" | "hour" | "minute";

/** The parts, in the order the field shows them. */
const PARTS: readonly Part[] = ["day", "month", "year", "hour", "minute"];

/** The characters each part is sized for. */
const PART_CHARACTERS: Readonly<Record<Part, number>> = {
  day: 2,
  month: 2,
  year: 4,
  hour: 2,
  minute: 2,
};

/** The label of each part, in the staff interface's locale. */
export type DateTimePartLabels = Readonly<Record<Part, string>>;

/** The properties of a date and time field. */
export interface DateTimeFieldProps {
  /** The label of the whole field, its accessible name. */
  readonly label: string;
  /** The label of each part. */
  readonly partLabels: DateTimePartLabels;
  /**
   * The instant first shown, an RFC 3339 time. Another one given later, which
   * is not what was entered, is shown in its place.
   */
  readonly defaultValue?: string;
  /**
   * What a change does: it is given the instant, in RFC 3339 in UTC, of
   * the time entered, `null` while the parts entered name no time, and
   * `undefined` while none is entered.
   */
  readonly onChange?: (instant: string | null | undefined) => void;
  /** The time zone the time is entered in; the browser's when omitted. */
  readonly timeZone?: string;
  /** What the field is for, shown under it. */
  readonly description?: string;
  /** Why the time is refused; the field is shown invalid while it is given. */
  readonly errorMessage?: string;
  /** Whether a time is required. */
  readonly isRequired?: boolean;
  /** Whether the field takes no time until it is possible. */
  readonly isDisabled?: boolean;
}

/** The text of each part of `instant` in `timeZone`. */
function partsOf(
  instant: string | undefined,
  timeZone: string,
): Record<Part, string> {
  if (instant === undefined) {
    return { day: "", month: "", year: "", hour: "", minute: "" };
  }
  const clock = wallClockOf(instant, timeZone);
  const twoDigits = (value: number) => String(value).padStart(2, "0");
  return {
    day: twoDigits(clock.day),
    month: twoDigits(clock.month),
    year: String(clock.year),
    hour: twoDigits(clock.hour),
    minute: twoDigits(clock.minute),
  };
}

/**
 * The instant the texts of `parts` name in `timeZone`, `null` when they
 * name none, and `undefined` when every one is empty.
 */
function instantOfParts(
  parts: Readonly<Record<Part, string>>,
  timeZone: string,
): string | null | undefined {
  if (PARTS.every((part) => parts[part] === "")) {
    return undefined;
  }
  if (PARTS.some((part) => !/^\d+$/.test(parts[part]))) {
    return null;
  }
  return (
    instantOf(
      {
        year: Number(parts.year),
        month: Number(parts.month),
        day: Number(parts.day),
        hour: Number(parts.hour),
        minute: Number(parts.minute),
      },
      timeZone,
    ) ?? null
  );
}

/** A date and time field. */
export function DateTimeField({
  label,
  partLabels,
  defaultValue,
  onChange,
  timeZone = localTimeZone(),
  description,
  errorMessage,
  isRequired = false,
  isDisabled = false,
}: DateTimeFieldProps): ReactNode {
  const ids = useFieldIds();
  const [parts, setParts] = useState(() => partsOf(defaultValue, timeZone));
  const [given, setGiven] = useState(defaultValue);
  if (defaultValue !== given) {
    setGiven(defaultValue);
    const others = partsOf(defaultValue, timeZone);
    // No instant is given while what is entered names none.
    if (
      defaultValue !== undefined &&
      instantOfParts(others, timeZone) !== instantOfParts(parts, timeZone)
    ) {
      setParts(others);
    }
  }
  const change = (part: Part, text: string) => {
    const changed = { ...parts, [part]: text };
    setParts(changed);
    onChange?.(instantOfParts(changed, timeZone));
  };
  return (
    <fieldset
      className="provatia-field"
      disabled={isDisabled}
      aria-describedby={describedBy(ids, description, errorMessage)}
    >
      <legend className="provatia-field-label">{label}</legend>
      <div className="provatia-date-time-parts">
        {PARTS.map((part) => (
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
              value={parts[part]}
              required={isRequired}
              aria-invalid={errorMessage === undefined ? undefined : true}
              onChange={(event) => {
                change(part, event.target.value);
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
