import "@provatia/tokens/tokens.css";
import { useState } from "react";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { Button } from "../../../src/components/button.tsx";
import "../../../src/components/components.css";
import {
  OrderedList,
  type OrderedListProps,
} from "../../../src/components/ordered-list.tsx";
import { buttonOf, showScreen } from "../../support.tsx";

/** A list of three entries whose order the page holds. */
function Items({ heading }: Pick<OrderedListProps<string>, "heading">) {
  const [items, setItems] = useState(["Moons", "Mars", "Jupiter"]);
  return (
    <OrderedList
      label="Items"
      items={items}
      itemKey={(item) => item}
      itemName={(item) => item}
      {...(heading === undefined ? {} : { heading })}
      moveUpLabel={(name) => `Move ${name} up`}
      moveDownLabel={(name) => `Move ${name} down`}
      movedText={(name, place) => `${name} is number ${String(place)}`}
      onMove={(from, to) => {
        setItems((before) => {
          const after = [...before];
          after.splice(to, 0, ...after.splice(from, 1));
          return after;
        });
      }}
    >
      {(item) => (
        <>
          <p>{item}</p>
          <Button variant="text" label={`Remove ${item}`}>
            Remove
          </Button>
        </>
      )}
    </OrderedList>
  );
}

/** The entries of `host`, in the order shown. */
function entries(host: HTMLElement): (string | null)[] {
  return [...host.querySelectorAll("li p")].map((entry) => entry.textContent);
}

/** The buttons of the entry `place` of `host`, from 0, in the order of keys. */
function buttonsOf(host: HTMLElement, place: number): string[] {
  return [
    ...(host.querySelectorAll("li")[place]?.querySelectorAll("button") ?? []),
  ].map((button) => `${button.ariaLabel ?? ""} (${button.textContent})`);
}

test("a key moves an entry again and again, as far as it goes, and keeps the focus", async () => {
  const { host } = showScreen(<Items />);
  buttonOf(host, "Move Jupiter up").focus();
  await userEvent.keyboard("{Enter}");
  expect(entries(host)).toEqual(["Moons", "Jupiter", "Mars"]);
  expect(document.activeElement).toBe(buttonOf(host, "Move Jupiter up"));
  expect(host.querySelector('[role="status"]')?.textContent).toBe(
    "Jupiter is number 2",
  );
  await userEvent.keyboard(" ");
  expect(entries(host)).toEqual(["Jupiter", "Moons", "Mars"]);
  const button = buttonOf(host, "Move Jupiter up");
  expect(document.activeElement).toBe(button);
  expect(button.getAttribute("aria-disabled")).toBe("true");
  await userEvent.keyboard("{Enter}");
  expect(entries(host)).toEqual(["Jupiter", "Moons", "Mars"]);
});

test("a pointer moves an entry down", async () => {
  const { host } = showScreen(<Items />);
  await userEvent.click(buttonOf(host, "Move Moons down"));
  expect(entries(host)).toEqual(["Mars", "Moons", "Jupiter"]);
  expect(document.activeElement).toBe(buttonOf(host, "Move Moons down"));
});

test("an entry is read as a row: its place, its name, what is done with it, and then Up and Down, named for it", () => {
  const { host } = showScreen(<Items />);
  const entry = host.querySelector("li");
  expect(getComputedStyle(entry ?? host, "::before").content).toBe(
    "counter(provatia-place)",
  );
  expect(buttonsOf(host, 0)).toEqual([
    "Remove Moons (Remove)",
    "Move Moons up ()",
    "Move Moons down ()",
  ]);
});

test("an entry that is a form has its heading on the line of the buttons that move it, which a key reaches before the form", () => {
  const { host } = showScreen(
    <Items heading={(item) => <h3>{`Section ${item}`}</h3>} />,
  );
  const entry = host.querySelectorAll("li")[1];
  const line = (element: Element | null | undefined) => {
    const box = element?.getBoundingClientRect();
    return box === undefined ? NaN : Math.round(box.top + box.height / 2);
  };
  expect(line(entry?.querySelector("h3"))).toBe(
    line(entry?.querySelector("button")),
  );
  expect(buttonsOf(host, 1)).toEqual([
    "Move Mars up ()",
    "Move Mars down ()",
    "Remove Mars (Remove)",
  ]);
});

test("a change the screen makes of the entries is announced when it changes", () => {
  const list = (announcement?: string) => (
    <OrderedList
      label="Items"
      items={["Moons"]}
      itemKey={(item) => item}
      itemName={(item) => item}
      moveUpLabel={(name) => name}
      moveDownLabel={(name) => name}
      movedText={(name) => name}
      {...(announcement === undefined ? {} : { announcement })}
      onMove={() => undefined}
    >
      {(item) => item}
    </OrderedList>
  );
  const { host, show } = showScreen(list());
  const said = () => host.querySelector('[role="status"]')?.textContent;
  expect(said()).toBe("");
  show(list("Mars is removed."));
  expect(said()).toBe("Mars is removed.");
  show(list("Jupiter is added."));
  expect(said()).toBe("Jupiter is added.");
});

test("the arrows of an entry say whom they move, to a screen reader and to a pointer that rests on them, and are as large as any target", () => {
  const { host } = showScreen(<Items />);
  const up = buttonOf(host, "Move Mars up");
  expect(up.title).toBe("Move Mars up");
  expect(up.textContent).toBe("");
  const { width, height } = up.getBoundingClientRect();
  expect([width, height]).toEqual([44, 44]);
});

test("at 320 CSS pixels a name has a line, and what removes the entry and its arrows the next", async () => {
  await page.viewport(320, 640);
  const { host } = showScreen(<Items />);
  const middles = ["Remove Moons", "Move Moons up", "Move Moons down"].map(
    (name) => {
      const { top, bottom } = buttonOf(host, name).getBoundingClientRect();
      return Math.round((top + bottom) / 2);
    },
  );
  expect(new Set(middles).size).toBe(1);
  expect(
    host.querySelector("li p")?.getBoundingClientRect().bottom,
  ).toBeLessThanOrEqual(
    buttonOf(host, "Remove Moons").getBoundingClientRect().top,
  );
});
