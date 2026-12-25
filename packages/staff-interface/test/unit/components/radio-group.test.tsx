import "@provatia/tokens/tokens.css";
import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../../src/components/components.css";
import { RadioGroup } from "../../../src/components/radio-group.tsx";
import { showScreen } from "../../support.tsx";

/** How an examination settles two marks that differ. */
type Resolution = "higher" | "lower" | "mean";

/** The choices of a resolution, as a page gives them in its locale. */
const OPTIONS: readonly { value: Resolution; label: string }[] = [
  { value: "higher", label: "The higher" },
  { value: "lower", label: "The lower" },
  { value: "mean", label: "The mean" },
];

test("one stop of the Tab key reaches the group, and the arrow keys choose in it", async () => {
  const given: Resolution[] = [];
  function Marking() {
    const [resolution, setResolution] = useState<Resolution>();
    return (
      <>
        <RadioGroup
          label="Score of two marks that differ"
          options={OPTIONS}
          value={resolution}
          onChange={(chosen) => {
            given.push(chosen);
            setResolution(chosen);
          }}
        />
        <button type="button">Save</button>
      </>
    );
  }
  const { host } = showScreen(<Marking />);
  const radios = [...host.querySelectorAll("input")];
  expect(radios.map((radio) => radio.checked)).toEqual([false, false, false]);
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(radios[0]);
  await userEvent.keyboard(" {ArrowDown}{ArrowDown}{ArrowDown}{ArrowUp}");
  expect(given).toEqual(["higher", "lower", "mean", "higher", "mean"]);
  expect(radios.map((radio) => radio.checked)).toEqual([false, false, true]);
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement?.textContent).toBe("Save");
});

test("the group is named by its label, and each choice is described by the group's error", () => {
  const { host } = showScreen(
    <RadioGroup
      label="Score of two marks that differ"
      options={OPTIONS}
      value={undefined}
      errorMessage="Choose how two marks that differ are resolved."
    />,
  );
  const group = host.querySelector('[role="radiogroup"]');
  expect(
    document.getElementById(group?.getAttribute("aria-labelledby") ?? "")
      ?.textContent,
  ).toBe("Score of two marks that differ");
  expect(group?.getAttribute("aria-invalid")).toBe("true");
  for (const radio of host.querySelectorAll("input")) {
    const described = radio.getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(described)?.textContent).toBe(
      "Choose how two marks that differ are resolved.",
    );
  }
});

test("choices whose labels take several lines stand apart, and one of one line is as high as a target", () => {
  const { host } = showScreen(
    <div style={{ width: "120px" }}>
      <RadioGroup
        label="Score of two marks that differ"
        options={[
          {
            value: "higher",
            label: "The higher of the marks that two markers gave",
          },
          {
            value: "lower",
            label: "The lower of the marks that two markers gave",
          },
          { value: "mean", label: "The mean" },
        ]}
        value="mean"
      />
    </div>,
  );
  const [higher, lower, mean] = [
    ...host.querySelectorAll(".provatia-choice"),
  ].map((choice) => ({
    choice: choice.getBoundingClientRect(),
    text: choice.querySelector("span")?.getBoundingClientRect(),
  }));
  expect(higher?.text?.height).toBeGreaterThan(44);
  expect(
    (lower?.text?.top ?? 0) - (higher?.text?.bottom ?? 0),
  ).toBeGreaterThanOrEqual(8);
  expect(mean?.choice.height).toBe(44);
});
