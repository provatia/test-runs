import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { Checkbox } from "../../../src/components/checkbox.tsx";
import { showScreen } from "../../support.tsx";

/** The `input` of the checkbox of `host`. */
function inputOf(host: HTMLElement): HTMLInputElement {
  const input = host.querySelector("input");
  if (input === null) {
    throw new Error("the page shows no checkbox");
  }
  return input;
}

test("the space key and a press of the label check and clear a checkbox", async () => {
  const given: boolean[] = [];
  function Role() {
    const [isMarker, setIsMarker] = useState(false);
    return (
      <Checkbox
        label="Marker"
        isSelected={isMarker}
        onChange={(isSelected) => {
          given.push(isSelected);
          setIsMarker(isSelected);
        }}
      />
    );
  }
  const { host } = showScreen(<Role />);
  const input = inputOf(host);
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(input);
  await userEvent.keyboard(" ");
  expect(input.checked).toBe(true);
  await userEvent.click(host.querySelector("label") ?? host);
  expect(input.checked).toBe(false);
  expect(given).toEqual([true, false]);
});

test("a checkbox is named by its label alone and described by its description and its error", () => {
  const { host } = showScreen(
    <Checkbox
      label="Marker"
      isSelected={false}
      description="Marks responses."
      errorMessage="A staff member has one role at least."
    />,
  );
  const input = inputOf(host);
  expect(input.labels?.[0]?.textContent).toBe("Marker");
  expect(
    (input.getAttribute("aria-describedby") ?? "")
      .split(" ")
      .map((id) => document.getElementById(id)?.textContent),
  ).toEqual(["Marks responses.", "A staff member has one role at least."]);
  expect(input.getAttribute("aria-invalid")).toBe("true");
});

test("a label that is not shown names its checkbox and is pressed as one", async () => {
  const given: boolean[] = [];
  const { host } = showScreen(
    <Checkbox
      label="Select: Moons"
      isLabelHidden
      isSelected={false}
      onChange={(isSelected) => given.push(isSelected)}
    />,
  );
  expect(inputOf(host).labels?.[0]?.textContent).toBe("Select: Moons");
  await userEvent.click(inputOf(host));
  expect(given).toEqual([true]);
});
