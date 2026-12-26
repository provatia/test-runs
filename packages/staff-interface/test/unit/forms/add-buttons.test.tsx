import "@provatia/tokens/tokens.css";

import { expect, test } from "vitest";

import "../../../src/components/components.css";
import { AddButtons } from "../../../src/forms/add-buttons.tsx";
import { buttonOf, showScreen } from "../../support.tsx";

test("how many there may be stands beside the last button, whose box ends before it", () => {
  const { host } = showScreen(
    <AddButtons
      full="There may be 5."
      buttons={[
        { label: "Add a choice", onPress: () => undefined },
        { label: "Add a rule", onPress: () => undefined },
      ]}
    />,
  );
  const first = buttonOf(host, "Add a choice").getBoundingClientRect();
  const last = buttonOf(host, "Add a rule").getBoundingClientRect();
  const said = host.querySelector("[role=status]")?.getBoundingClientRect();
  expect(said?.top).toBeLessThan(last.bottom);
  expect(last.left).toBeGreaterThanOrEqual(first.right);
  expect(said?.left).toBeGreaterThanOrEqual(last.right);
});
