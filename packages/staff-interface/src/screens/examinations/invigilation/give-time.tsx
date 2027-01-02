/**
 * Giving more time to a candidate, or to everyone who writes: the minutes,
 * in one press, and what they are added to where the time of several units of
 * the test runs. Time given is not taken back, which it says, so each choice
 * names how much it is.
 */
import { type ReactNode, useId, useState } from "react";

import { type Act, Button, Select } from "../../../components/index.ts";
import { enteredNumber } from "../../../language/entered-number.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { shownMinutes } from "../../../time/shown.ts";
import { MINUTE_SECONDS } from "../../../time/units.ts";

/** The minutes offered. */
const MINUTES = [5, 10, 15, 30];

/** The choice, in a popover, whose request `onGive` is given. */
export function TimeChoice({
  label,
  units,
  unitName,
  onGive,
}: {
  /** To whom the time is given, as `More time for Citra`. */
  readonly label: string;
  /**
   * The QTI identifiers of the units whose time runs, one at least: the whole
   * test first, where it has a limit.
   */
  readonly units: readonly string[];
  readonly unitName: (identifier: string) => string;
  /** Is given what to ask for, and how much time that is, in words. */
  readonly onGive: Act<[body: object, time: string]>;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const language = useLanguage();
  const id = useId();
  const stays = useId();
  const [chosen, setChosen] = useState("");
  const unit = units.includes(chosen) ? chosen : (units[0] ?? "");
  const [other, setOther] = useState("");
  const give = (minutes: number | string) => {
    onGive(
      {
        // What is no number is sent as entered, for the API to refuse.
        seconds:
          typeof minutes === "number" ? minutes * MINUTE_SECONDS : minutes,
        unit,
      },
      typeof minutes === "number" ? shownMinutes(minutes, language) : minutes,
    );
  };
  return (
    <>
      <p id={stays}>{words.timeStays}</p>
      <ul className="staff-options" aria-label={label}>
        {MINUTES.map((minutes) => (
          <li key={minutes}>
            <Button
              variant="text"
              describedBy={stays}
              onPress={() => give(minutes)}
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
            onChange={(event) => setOther(event.target.value)}
          />
          <Button type="submit" describedBy={stays}>
            {words.give}
          </Button>
        </span>
      </form>
      {units.length < 2 ? null : (
        <Select<string>
          label={words.unit}
          value={unit}
          options={units.map((each) => ({
            value: each,
            label: unitName(each),
          }))}
          onChange={setChosen}
        />
      )}
    </>
  );
}
