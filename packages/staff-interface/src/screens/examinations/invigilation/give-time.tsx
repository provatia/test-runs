/**
 * Giving more time to a candidate, or to everyone who writes: the minutes,
 * in one press, and the part of the test they are added to where more than
 * the whole of it has a limit. Time given is not taken back, so each choice
 * names how much it is.
 */
import type { ObservedEntry } from "@provatia/platform-client";
import { type ReactNode, useId, useState } from "react";

import { Button, Select } from "../../../components/index.ts";
import { enteredNumber } from "../../../language/entered-number.ts";
import { shownMinutes } from "../../../language/time.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { MINUTE_SECONDS } from "../../../time-units.ts";

/** The minutes offered. */
const MINUTES = [5, 10, 15, 30];

/** The timed units active in the attempts of `entries`, each once. */
export function timedUnits(
  entries: readonly ObservedEntry[],
): readonly string[] {
  return [
    ...new Set(
      entries.flatMap(
        ({ attempt }) =>
          attempt?.remaining_times.map(({ identifier }) => identifier) ?? [],
      ),
    ),
  ];
}

/** The choice, in a popover, whose request `onGive` is given. */
export function TimeChoice({
  label,
  units,
  onGive,
}: {
  /** To whom the time is given, as `More time for Citra`. */
  readonly label: string;
  readonly units: readonly string[];
  readonly onGive: (body: object, minutes: number | string) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const language = useLanguage();
  const id = useId();
  const [unit, setUnit] = useState("");
  const [other, setOther] = useState("");
  const give = (minutes: number | string) => {
    onGive(
      {
        // What is no number is sent as entered, for the API to refuse.
        seconds:
          typeof minutes === "number" ? minutes * MINUTE_SECONDS : minutes,
        ...(unit === "" ? {} : { unit }),
      },
      minutes,
    );
  };
  return (
    <>
      <ul className="staff-options" aria-label={label}>
        {MINUTES.map((minutes) => (
          <li key={minutes}>
            <Button
              variant="text"
              onPress={() => {
                give(minutes);
              }}
            >
              {words.giveMinutes(shownMinutes(minutes, language))}
            </Button>
          </li>
        ))}
      </ul>
      <form
        className="staff-another"
        onSubmit={(event) => {
          event.preventDefault();
          give(enteredNumber(other));
        }}
      >
        <label htmlFor={id}>{words.otherMinutes}</label>
        <span className="staff-actions">
          <input
            id={id}
            className="provatia-field-control"
            inputMode="numeric"
            size={4}
            value={other}
            onChange={(event) => {
              setOther(event.target.value);
            }}
          />
          <Button type="submit">{words.give}</Button>
        </span>
      </form>
      {units.length < 2 ? null : (
        <Select<string>
          label={words.unit}
          value={unit}
          options={[
            { value: "", label: words.wholeTest },
            ...units.map((each) => ({ value: each, label: each })),
          ]}
          onChange={setUnit}
        />
      )}
    </>
  );
}
