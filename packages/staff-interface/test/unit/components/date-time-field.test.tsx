import "@provatia/tokens/tokens.css";
import { useState } from "react";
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

test("2027-01-11 15:00 entered in Asia/Jakarta gives 2027-01-11T08:00:00Z", async () => {
  const given: (string | null | undefined)[] = [];
  const { host } = showScreen(
    <DateTimeField
      label="Opens at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
      onChange={(instant) => given.push(instant)}
    />,
  );
  await userEvent.type(part(host, "Day"), "11");
  await userEvent.type(part(host, "Month"), "01");
  await userEvent.type(part(host, "Year"), "2027");
  await userEvent.type(part(host, "Hour"), "15");
  expect(given.at(-1)).toBeNull();
  await userEvent.type(part(host, "Minute"), "00");
  expect(given.at(-1)).toBe("2027-01-11T08:00:00Z");
});

test("a field whose parts are all cleared gives no time, and one part left gives a time that is none", async () => {
  const given: (string | null | undefined)[] = [];
  const { host } = showScreen(
    <DateTimeField
      label="Expires at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
      onChange={(instant) => given.push(instant)}
    />,
  );
  await userEvent.type(part(host, "Day"), "1");
  expect(given.at(-1)).toBeNull();
  await userEvent.clear(part(host, "Day"));
  expect(given.at(-1)).toBeUndefined();
});

test("a time given is shown in the field's time zone", () => {
  const { host } = showScreen(
    <DateTimeField
      label="Opens at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
      defaultValue="2027-01-11T08:00:00Z"
    />,
  );
  expect(
    Object.keys(PART_LABELS).map(
      (key) => part(host, PART_LABELS[key as keyof typeof PART_LABELS]).value,
    ),
  ).toEqual(["11", "01", "2027", "15", "00"]);
});

test("the group is named by its label and described by its error", () => {
  const { host } = showScreen(
    <DateTimeField
      label="Closes at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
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

test("a field shows a time given to it later, and leaves what is entered as it was written", async () => {
  let give: (instant: string | null | undefined) => void = () => undefined;
  function Form() {
    const [time, setTime] = useState<string | null | undefined>(
      "2027-01-11T08:00:00Z",
    );
    give = setTime;
    return (
      <DateTimeField
        label="Opens at"
        partLabels={PART_LABELS}
        timeZone="Asia/Jakarta"
        {...(typeof time === "string" ? { defaultValue: time } : {})}
        onChange={setTime}
      />
    );
  }
  const { host } = showScreen(<Form />);
  await userEvent.clear(part(host, "Day"));
  expect(part(host, "Month").value).toBe("01");
  await userEvent.type(part(host, "Day"), "9");
  expect(part(host, "Day").value).toBe("9");

  give("2027-02-12T09:30:00Z");

  await expect.poll(() => part(host, "Day").value).toBe("12");
  expect(part(host, "Month").value).toBe("02");
  expect(part(host, "Hour").value).toBe("16");
});

/** platform/staff-interface/accessibility#Text enlarged on a phone */
test("every digit of a time is seen 320 pixels wide, with text at 200% too", async () => {
  await page.viewport(320, 640);
  const { host } = showScreen(
    <DateTimeField
      label="Opens at"
      partLabels={PART_LABELS}
      timeZone="Asia/Jakarta"
      defaultValue="2027-01-11T08:00:00Z"
    />,
  );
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
