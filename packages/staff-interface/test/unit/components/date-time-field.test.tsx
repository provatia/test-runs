import "@provatia/tokens/tokens.css";
import { type ReactNode, useState } from "react";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import "../../../src/components/components.css";
import { DateTimeField } from "../../../src/components/date-time-field.tsx";
import { showScreen } from "../../support.tsx";

/** The labels of the parts, as a page gives them in its locale. */
const PART_LABELS = {
  day: "Day",
  month: "Month",
  year: "Year",
  hour: "Hour",
  minute: "Minute",
};

/** The field of the part of `host` labelled `label`. */
function part(host: HTMLElement, label: string): HTMLInputElement {
  const field = [...host.querySelectorAll("label")].find(
    (each) => each.textContent === label,
  )?.control;
  if (!(field instanceof HTMLInputElement)) {
    throw new Error(`no field is labelled ${label}`);
  }
  return field;
}

/** What each part of the field in `host` shows, in their order. */
function shown(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll("input")].map(({ value }) => value);
}

/** Replaces what the part of `host` labelled `label` holds with `text`. */
async function enter(
  host: HTMLElement,
  label: string,
  text: string,
): Promise<void> {
  await userEvent.clear(part(host, label));
  await userEvent.type(part(host, label), text);
}

/** A date and time field of a form that holds `initial`, and what it holds. */
function showForm(
  initial: string,
  field: (value: string, onChange: (value: string) => void) => ReactNode = (
    value,
    onChange,
  ) => (
    <DateTimeField
      label="Opens at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
      value={value}
      onChange={onChange}
    />
  ),
) {
  const form = {
    value: initial,
    give: (value: string) => {
      form.value = value;
    },
  };
  function Form() {
    const [value, setValue] = useState(form.value);
    form.value = value;
    form.give = setValue;
    return field(value, setValue);
  }
  const { host, show } = showScreen(<Form />);
  return {
    host,
    form,
    /** Leaves the screen of the form, whose draft is kept, and returns. */
    leaveAndReturn: () => {
      show(null);
      show(<Form />);
    },
  };
}

test("2027-01-11 15:00 entered in Asia/Jakarta gives 2027-01-11T08:00:00Z", async () => {
  const { host, form } = showForm("");
  await userEvent.type(part(host, "Day"), "11");
  await userEvent.type(part(host, "Month"), "01");
  await userEvent.type(part(host, "Year"), "2027");
  await userEvent.type(part(host, "Hour"), "15");
  await userEvent.type(part(host, "Minute"), "00");
  expect(form.value).toBe("2027-01-11T08:00:00Z");
});

test("a field whose parts are all cleared has no value", async () => {
  const { host, form } = showForm("");
  await userEvent.type(part(host, "Day"), "1");
  expect(form.value).not.toBe("");
  await userEvent.clear(part(host, "Day"));
  expect(form.value).toBe("");
});

test.each([
  ["a day that its month lacks", ["31", "02", "2027", "15", "00"]],
  ["a minute alone", ["", "", "", "", "5"]],
  ["letters", ["11", "Ja", "2027", "15", "00"]],
])(
  "%s is no time, and is in its parts when the screen is returned to",
  async (_, entered) => {
    const { host, form, leaveAndReturn } = showForm("");
    for (const [index, text] of entered.entries()) {
      if (text !== "") {
        await enter(host, Object.values(PART_LABELS)[index] ?? "", text);
      }
    }
    expect(Date.parse(form.value.replaceAll("\n", "|"))).toBeNaN();
    leaveAndReturn();
    expect(shown(host)).toEqual(entered);
  },
);

/** platform/staff-interface/accessibility#Hour typed over another */
test("what is typed into a part that was pressed takes the place of what it held", async () => {
  const { host, form } = showForm("2027-01-11T01:00:00Z");
  expect(shown(host)).toEqual(["11", "01", "2027", "08", "00"]);
  await userEvent.click(part(host, "Hour"));
  await userEvent.keyboard("20");
  await userEvent.click(part(host, "Minute"));
  await userEvent.keyboard("49");
  expect(form.value).toBe("2027-01-11T13:49:00Z");
});

test("a day typed over digit by digit stays as it is typed", async () => {
  const { host, form } = showForm("2027-01-12T08:00:00Z");
  const day = part(host, "Day");
  await userEvent.click(day);
  await userEvent.keyboard("{End}{Backspace}");
  expect(day.value).toBe("1");
  expect(form.value).toBe("2027-01-01T08:00:00Z");
  await userEvent.keyboard("5");
  expect(day.value).toBe("15");
  expect(form.value).toBe("2027-01-15T08:00:00Z");
});

test("a time given in the place of what is typed is shown, and one taken away empties the field", async () => {
  const { host, form } = showForm("2027-01-11T08:00:00Z");
  expect(shown(host)).toEqual(["11", "01", "2027", "15", "00"]);
  await userEvent.clear(part(host, "Day"));
  await userEvent.type(part(host, "Day"), "9");
  form.give("2027-02-12T09:30:00Z");
  await expect
    .poll(() => shown(host))
    .toEqual(["12", "02", "2027", "16", "30"]);
  await userEvent.clear(part(host, "Hour"));
  form.give("");
  await expect.poll(() => shown(host)).toEqual(["", "", "", "", ""]);
});

test("a field of a date alone gives the date entered in it, and what is none as it was entered", async () => {
  const { host, form, leaveAndReturn } = showForm(
    "2027-01-11",
    (value, onChange) => (
      <DateTimeField
        alone="date"
        label="From"
        partLabels={PART_LABELS}
        value={value}
        onChange={onChange}
      />
    ),
  );
  expect(shown(host)).toEqual(["11", "01", "2027"]);
  await enter(host, "Day", "28");
  await enter(host, "Month", "2");
  expect(form.value).toBe("2027-02-28");
  await enter(host, "Day", "30");
  expect(form.value).not.toMatch(/^\d{4}-\d{2}-\d{2}$/);
  leaveAndReturn();
  expect(shown(host)).toEqual(["30", "2", "2027"]);
});

test("a field whose screen takes only whole dates keeps what is typed, a year by its 4 digits", async () => {
  const { host } = showForm("2027-01-11", (value, onChange) => (
    <DateTimeField
      alone="date"
      label="From"
      partLabels={PART_LABELS}
      value={value}
      onChange={(entered) => {
        if (/^\d{4}-\d{2}-\d{2}$/.test(entered)) {
          onChange(entered);
        }
      }}
    />
  ));
  await userEvent.clear(part(host, "Year"));
  await userEvent.type(part(host, "Year"), "20");
  expect(shown(host)).toEqual(["11", "01", "20"]);
});

test("the group is named by its label and described by its error", () => {
  const { host } = showScreen(
    <DateTimeField
      label="Closes at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
      value=""
      onChange={() => undefined}
      errorMessage="The examination closes after it opens."
    />,
  );
  const group = host.querySelector("fieldset");
  const described = group?.getAttribute("aria-describedby") ?? "";
  expect(group?.querySelector("legend")?.textContent).toBe("Closes at");
  expect(document.getElementById(described)?.textContent).toBe(
    "The examination closes after it opens.",
  );
  expect(part(host, "Day").getAttribute("aria-invalid")).toBe("true");
});

/** platform/staff-interface/accessibility#Required field left to fill in */
test("the empty parts of a time that is required are not invalid", () => {
  const { host } = showScreen(
    <DateTimeField
      label="Opens at"
      partLabels={PART_LABELS}
      value=""
      onChange={() => undefined}
      isRequired
    />,
  );
  const day = part(host, "Day");
  expect(day.ariaRequired).toBe("true");
  expect(day.validity.valid).toBe(true);
});

/** platform/staff-interface/accessibility#Text enlarged on a phone */
test("every digit of a time is seen 320 pixels wide, with text at 200% too", async () => {
  await page.viewport(320, 640);
  const { host } = showForm("2027-01-11T08:00:00Z");
  const cut = () =>
    Object.values(PART_LABELS).filter((label) => {
      const { clientWidth, scrollWidth } = part(host, label);
      return scrollWidth > clientWidth;
    });
  const tops = () =>
    new Set(
      Object.values(PART_LABELS).map(
        (label) => part(host, label).getBoundingClientRect().top,
      ),
    );
  expect(cut()).toEqual([]);
  expect(tops().size).toBe(1);
  document.documentElement.style.fontSize = "200%";
  try {
    expect(cut()).toEqual([]);
    expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(320);
  } finally {
    document.documentElement.style.fontSize = "";
  }
});
