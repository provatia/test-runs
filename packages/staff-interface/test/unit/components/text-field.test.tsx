import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { TextField } from "../../../src/components/text-field.tsx";
import { showScreen } from "../../support.tsx";

/** A form with a field of `lines`, which counts its submissions. */
function Incident({
  lines,
  onSubmit,
}: {
  readonly lines?: number;
  readonly onSubmit: () => void;
}) {
  const [text, setText] = useState("");
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <TextField
        label="What happened"
        value={text}
        onChange={setText}
        {...(lines === undefined ? {} : { lines })}
      />
      <button type="submit">Record</button>
    </form>
  );
}

test("Enter breaks the line in a field of several lines, and submits the form of one", async () => {
  let submitted = 0;
  const { host: several } = showScreen(
    <Incident
      lines={3}
      onSubmit={() => {
        submitted += 1;
      }}
    />,
  );
  const area = several.querySelector("textarea");
  expect(area?.rows).toBe(3);
  await userEvent.keyboard("{Tab}A telephone{Enter}taken away");
  expect(area?.value).toBe("A telephone\ntaken away");
  expect(submitted).toBe(0);
  several.remove();

  const { host: one } = showScreen(
    <Incident
      onSubmit={() => {
        submitted += 1;
      }}
    />,
  );
  one.querySelector("input")?.focus();
  await userEvent.keyboard("A telephone{Enter}");
  expect(submitted).toBe(1);
});

/** platform/staff-interface/accessibility#Required field left to fill in */
test("an empty field that is required is not invalid", () => {
  const { host } = showScreen(<TextField label="Email address" isRequired />);
  const field = host.querySelector("input");
  expect(field?.ariaRequired).toBe("true");
  expect(field?.validity.valid).toBe(true);
});
