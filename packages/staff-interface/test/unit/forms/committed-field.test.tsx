import { type ReactNode, useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { CommittedField } from "../../../src/forms/committed-field.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../src/locales/localization.tsx";
import { drawn, showScreen } from "../../support.tsx";

/**
 * Shows a field of `asked`, whose value is what it gave last, with another
 * after it, and the values it gave.
 */
function showField(
  asked: Pick<Parameters<typeof CommittedField>[0], "alone" | "value"> &
    Partial<Parameters<typeof CommittedField>[0]>,
  language: "en" | "id" = "en",
) {
  const given: string[] = [];
  let set: (value: string) => void;
  function Limit(): ReactNode {
    const [value, setValue] = useState(asked.value);
    set = setValue;
    return (
      <CommittedField
        label="Until"
        {...asked}
        value={value}
        onCommit={(entered) => {
          given.push(entered);
          setValue(entered);
        }}
      />
    );
  }
  const { host } = showScreen(
    <LocaleContext
      value={{ language, strings: { en: ENGLISH, id: INDONESIAN }[language] }}
    >
      <Limit />
      <input aria-label="Next" />
    </LocaleContext>,
  );
  /** Enters `text` in the place of what the part labelled `label` holds. */
  const enter = async (label: string, text: string) => {
    const part = [...host.querySelectorAll("label")].find(
      ({ textContent }) => textContent === label,
    )?.control;
    if (!(part instanceof HTMLInputElement)) {
      throw new Error(`no part is labelled ${label}`);
    }
    await userEvent.clear(part);
    if (text !== "") {
      await userEvent.type(part, text);
    }
    await drawn();
  };
  const leave = async () => {
    host.querySelector<HTMLElement>("[aria-label='Next']")?.focus();
    await drawn();
  };
  /** Has `value` count, as something else on the screen does. */
  const count = async (value: string) => {
    set(value);
    await drawn();
  };
  return { host, given, enter, leave, count };
}

/** What each part of the field in `host` shows, in their order. */
function shown(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll("fieldset input")].map(
    (part) => (part as HTMLInputElement).value,
  );
}

/** platform/staff-interface/accessibility#Date entered in Indonesian */
test("a date is entered by its parts, named in the words of the interface, and counts once it is left", async () => {
  const { given, enter, leave } = showField(
    { alone: "date", value: "2026-12-26" },
    "id",
  );
  await enter("Tanggal", "1");
  await enter("Bulan", "11");
  await enter("Tahun", "2027");
  expect(given).toEqual([]);
  await leave();
  expect(given).toEqual(["2027-11-01"]);
});

/** platform/staff-interface/accessibility#Date that does not exist */
test("a date that its month lacks changes nothing, which the field says once it is left", async () => {
  const { host, given, enter, leave } = showField({
    alone: "date",
    value: "2026-11-28",
  });
  await enter("Day", "31");
  expect(host.textContent).not.toContain(ENGLISH.time.rules.date);
  await leave();
  expect(host.textContent).toContain(ENGLISH.time.rules.date);
  expect(given).toEqual([]);
  await enter("Day", "30");
  expect(host.textContent).not.toContain(ENGLISH.time.rules.date);
  await leave();
  expect(given).toEqual(["2026-11-30"]);
});

/** platform/staff-interface/accessibility#Whole date pasted as a day */
test.each(["01/11/2027", "011"])(
  "%s in the place of a day is kept whole, and names no date",
  async (text) => {
    const { host, given, enter, leave } = showField({
      alone: "date",
      value: "2026-12-26",
    });
    // What a field cuts off, it cuts off what is typed and pasted alike.
    await enter("Day", text);
    await leave();
    expect(shown(host)).toEqual([text, "12", "2026"]);
    expect(host.textContent).toContain(ENGLISH.time.rules.date);
    expect(given).toEqual([]);
  },
);

test("a date that was refused is still to be corrected once another counts", async () => {
  const { host, enter, leave, count } = showField({
    alone: "date",
    value: "2027-06-28",
  });
  await enter("Day", "31");
  await leave();
  await count("2027-06-29");
  expect(shown(host)).toEqual(["31", "06", "2027"]);
  expect(host.textContent).toContain(ENGLISH.time.rules.date);
  await enter("Day", "30");
  await leave();
  await count("2027-06-28");
  expect(shown(host)).toEqual(["28", "06", "2027"]);
});

test("Enter has a time count, and one that no clock shows is told while the popover it stands in stays open", async () => {
  const { host, given, enter } = showField({
    alone: "time",
    value: "08:00",
    isRequired: true,
  });
  let isEnded = false;
  host.addEventListener("keydown", ({ key, defaultPrevented }) => {
    isEnded ||= key === "Enter" && !defaultPrevented;
  });
  await enter("Hour", "25");
  await userEvent.keyboard("{Enter}");
  await drawn();
  expect(isEnded).toBe(false);
  expect(host.textContent).toContain(ENGLISH.time.rules.time);
  await enter("Hour", "14");
  await enter("Minute", "30");
  await userEvent.keyboard("{Enter}");
  expect(isEnded).toBe(true);
  expect(given).toEqual(["14:30"]);
});

test("a date before the first that may count is told by the rule of its field", async () => {
  const { host, given, enter, leave } = showField({
    alone: "date",
    value: "2027-06-30",
    first: "2027-02-02",
    rule: "Not before the opening.",
  });
  await enter("Month", "1");
  await leave();
  expect(host.textContent).toContain("Not before the opening.");
  expect(given).toEqual([]);
});

test.each([
  ["counts where none is asked for", false, [""]],
  ["is told where one is required", true, []],
])("an empty date %s", async (_, isRequired, counted) => {
  const { host, given, enter, leave } = showField({
    alone: "date",
    value: "2027-06-30",
    isRequired,
  });
  for (const part of ["Day", "Month", "Year"]) {
    await enter(part, "");
  }
  await leave();
  expect(given).toEqual(counted);
  expect(host.textContent.includes(ENGLISH.time.rules.date)).toBe(isRequired);
});
