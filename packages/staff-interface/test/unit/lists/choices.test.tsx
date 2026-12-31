import type { ReactNode } from "react";
import { expect, test } from "vitest";

import {
  ChoiceBox,
  useChoices,
  useChosen,
} from "../../../src/lists/choices.tsx";
import { buttonOf, drawn, showScreen } from "../../support.tsx";

/** Two rows to choose from, and what is chosen of them. */
function Rows(): ReactNode {
  const choices = useChoices<string>();
  return (
    <>
      {["Ani", "Budi"].map((name) => (
        <ChoiceBox
          key={name}
          choices={choices}
          rowKey={name}
          value={name}
          label={name}
        />
      ))}
      <output>{useChosen(choices).join(", ")}</output>
      <button
        onClick={() => {
          choices.reset();
        }}
      >
        None
      </button>
    </>
  );
}

test("what is chosen follows each checkbox pressed, and is nothing once it is cleared", async () => {
  const { host } = showScreen(<Rows />);
  const [ani, budi] = host.querySelectorAll("input");
  const now = async () => {
    await drawn();
    return [
      host.querySelector("output")?.textContent,
      ani?.checked,
      budi?.checked,
    ];
  };
  budi?.click();
  ani?.click();
  expect(await now()).toEqual(["Budi, Ani", true, true]);
  budi?.click();
  expect(await now()).toEqual(["Ani", true, false]);
  buttonOf(host, "None").click();
  expect(await now()).toEqual(["", false, false]);
});
