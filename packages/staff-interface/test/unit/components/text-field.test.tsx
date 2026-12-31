import "@provatia/tokens/tokens.css";
import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../../src/components/components.css";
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

test("a field of a number is as wide as what is typed, also one that may go below 0", () => {
  const widthOf = (field: Partial<Parameters<typeof TextField>[0]>) => {
    const { host } = showScreen(
      <TextField label="Score" value="-1234.5678" {...field} />,
    );
    return host.querySelector("input")?.getBoundingClientRect().width;
  };
  const width = widthOf({ inputMode: "decimal" });
  expect(widthOf({ inputMode: "numeric" })).toBe(width);
  expect(widthOf({ inputMode: "text" })).toBe(width);
  expect(widthOf({ inputMode: "text", value: "-1" })).toBeLessThan(width ?? 0);
  expect(widthOf({})).toBeGreaterThan(width ?? Infinity);
});

/** platform/staff-interface/accessibility#Required field left to fill in */
test("an empty field that is required is not invalid", () => {
  const { host } = showScreen(<TextField label="Email address" isRequired />);
  const field = host.querySelector("input");
  expect(field?.ariaRequired).toBe("true");
  expect(field?.validity.valid).toBe(true);
});
