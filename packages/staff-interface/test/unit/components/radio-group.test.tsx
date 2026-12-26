import "@provatia/tokens/tokens.css";
import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../../src/components/components.css";
import { RadioGroup } from "../../../src/components/radio-group.tsx";
import { showScreen } from "../../support.tsx";

/** What candidates try before they start. */
type DeviceCheck = "none" | "sound" | "sound_and_microphone";

/** The choices of a device check, as a page gives them in its locale. */
const OPTIONS: readonly { value: DeviceCheck; label: string }[] = [
  { value: "none", label: "None" },
  { value: "sound", label: "Sound" },
  { value: "sound_and_microphone", label: "Sound and microphone" },
];

test("one stop of the Tab key reaches the group, and the arrow keys choose in it", async () => {
  const given: DeviceCheck[] = [];
  function Admission() {
    const [check, setCheck] = useState<DeviceCheck>();
    return (
      <>
        <RadioGroup
          label="Device check before Start"
          options={OPTIONS}
          value={check}
          onChange={(chosen) => {
            given.push(chosen);
            setCheck(chosen);
          }}
        />
        <button type="button">Save</button>
      </>
    );
  }
  const { host } = showScreen(<Admission />);
  const radios = [...host.querySelectorAll("input")];
  expect(radios.map((radio) => radio.checked)).toEqual([false, false, false]);
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(radios[0]);
  await userEvent.keyboard(" {ArrowDown}{ArrowDown}{ArrowDown}{ArrowUp}");
  expect(given).toEqual([
    "none",
    "sound",
    "sound_and_microphone",
    "none",
    "sound_and_microphone",
  ]);
  expect(radios.map((radio) => radio.checked)).toEqual([false, false, true]);
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement?.textContent).toBe("Save");
});

test("the group is named by its label, and each choice is described by the group's error", () => {
  const { host } = showScreen(
    <RadioGroup
      label="Device check before Start"
      options={OPTIONS}
      value={undefined}
      errorMessage="Choose what candidates try."
    />,
  );
  const group = host.querySelector('[role="radiogroup"]');
  expect(
    document.getElementById(group?.getAttribute("aria-labelledby") ?? "")
      ?.textContent,
  ).toBe("Device check before Start");
  expect(group?.getAttribute("aria-invalid")).toBe("true");
  for (const radio of host.querySelectorAll("input")) {
    const described = radio.getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(described)?.textContent).toBe(
      "Choose what candidates try.",
    );
  }
});

test("choices whose labels take several lines stand apart, and one of one line is as high as a target", () => {
  const { host } = showScreen(
    <div style={{ width: "120px" }}>
      <RadioGroup
        label="Device check before Start"
        options={[
          { value: "sound", label: "Sound: they hear a sample sound" },
          {
            value: "sound_and_microphone",
            label:
              "Sound and microphone: they also record their voice and hear it played back",
          },
          { value: "none", label: "None" },
        ]}
        value="none"
      />
    </div>,
  );
  const [sound, microphone, none] = [
    ...host.querySelectorAll(".provatia-choice"),
  ].map((choice) => ({
    choice: choice.getBoundingClientRect(),
    text: choice.querySelector("span")?.getBoundingClientRect(),
  }));
  expect(sound?.text?.height).toBeGreaterThan(44);
  expect(
    (microphone?.text?.top ?? 0) - (sound?.text?.bottom ?? 0),
  ).toBeGreaterThanOrEqual(8);
  expect(none?.choice.height).toBe(44);
});
