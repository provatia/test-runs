import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { Button, Popover, Row, Rows } from "../../../src/components/index.ts";
import { SteadySection } from "../../../src/lists/steady.tsx";
import { buttonOf, press, settle, showScreen } from "../../support.tsx";

/** What was pressed, in order. */
let pressed: string[] = [];

/** A list of `names`, each with the button of `act`. */
function People({
  names,
  act,
}: {
  readonly names: readonly string[];
  readonly act: string;
}): ReactNode {
  return (
    <SteadySection>
      <Rows label="People" rows={names} rowKey={(name) => name}>
        {(name) => (
          <Row
            title={name}
            actions={
              <Button
                label={`${act} ${name}`}
                onPress={() => {
                  pressed.push(`${act} ${name}`);
                }}
              >
                {act}
              </Button>
            }
          />
        )}
      </Rows>
    </SteadySection>
  );
}

/** platform/staff-interface/actions#Second press of two */
test("the second press of two does nothing to the row that has taken the place of the one removed", () => {
  pressed = [];
  settle(0);
  const { host, show } = showScreen(
    <People names={["Ani", "Budi"]} act="Remove" />,
  );
  press(buttonOf(host, "Remove Ani"));
  show(<People names={["Budi"]} act="Remove" />);
  press(buttonOf(host, "Remove Budi"));
  settle(500);
  press(buttonOf(host, "Remove Budi"));
  expect(pressed).toEqual(["Remove Ani"]);
  settle(1);
  press(buttonOf(host, "Remove Budi"));
  expect(pressed).toEqual(["Remove Ani", "Remove Budi"]);
});

test("the second press of two does not take back what the first did, where the button now offers that", () => {
  pressed = [];
  const { host, show } = showScreen(<People names={["Ani"]} act="Withdraw" />);
  press(buttonOf(host, "Withdraw Ani"));
  show(<People names={["Ani"]} act="Reinstate" />);
  press(buttonOf(host, "Reinstate Ani"));
  expect(pressed).toEqual(["Withdraw Ani"]);
  // A key is pressed for what the button says.
  buttonOf(host, "Reinstate Ani").click();
  expect(pressed).toEqual(["Withdraw Ani", "Reinstate Ani"]);
});

test("in a list that a button opens, the first press acts at once, and the second of two does nothing to the row that has come there", () => {
  pressed = [];
  settle(0);
  const list = (names: readonly string[]) => (
    <Popover label="Test">
      <div data-stays-open>
        <People names={names} act="Choose" />
      </div>
    </Popover>
  );
  const { host, show } = showScreen(list(["Ani", "Budi"]));
  press(buttonOf(host, "Test"));
  show(list(["Ani", "Budi"]));
  press(buttonOf(host, "Choose Ani"));
  expect(pressed).toEqual(["Choose Ani"]);
  show(list(["Budi"]));
  press(buttonOf(host, "Choose Budi"));
  expect(pressed).toEqual(["Choose Ani"]);
  settle();
  press(buttonOf(host, "Choose Budi"));
  expect(pressed).toEqual(["Choose Ani", "Choose Budi"]);
});

/** platform/staff-interface/actions#First press on a row that has just come */
test("a first press on a row that comes where nothing stood acts at once", () => {
  pressed = [];
  const { host, show } = showScreen(<People names={[]} act="Admit" />);
  show(<People names={["Ani"]} act="Admit" />);
  press(buttonOf(host, "Admit Ani"));
  show(<People names={["Ani", "Budi"]} act="Admit" />);
  press(buttonOf(host, "Admit Budi"));
  expect(pressed).toEqual(["Admit Ani", "Admit Budi"]);
});

test("a first press in what a button has opened acts, though the list was read again since", () => {
  pressed = [];
  const list = (names: readonly string[]) => (
    <SteadySection>
      <Popover label="Room">
        <Button
          onPress={() => {
            pressed.push("Save");
          }}
        >
          Save
        </Button>
      </Popover>
      <Rows label="People" rows={names} rowKey={(name) => name}>
        {(name) => <Row title={name} />}
      </Rows>
    </SteadySection>
  );
  const { host, show } = showScreen(list(["Ani"]));
  press(buttonOf(host, "Room"));
  show(list(["Ani"]));
  // Drawn beside its button where it is open, as the browser places it.
  const save = buttonOf(host, "Save");
  show(list(["Ani", "Budi"]));
  press(save);
  expect(pressed).toEqual(["Save"]);
});
