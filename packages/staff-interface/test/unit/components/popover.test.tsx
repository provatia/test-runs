import "@provatia/tokens/tokens.css";
import "../../../src/components/components.css";
import { pressEnterAt } from "@provatia/browser-testing/keys";
import { useState } from "react";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import {
  Button,
  CheckboxGroup,
  Popover,
} from "../../../src/components/index.ts";
import { drawn, showScreen } from "../../support.tsx";

/** What gives a candidate more time, with the minutes entered last. */
function MoreTime({
  isFinal = false,
  onGive = () => undefined,
}: {
  readonly isFinal?: boolean;
  readonly onGive?: () => void;
}) {
  return (
    <Popover label="More time" isFinal={isFinal}>
      <Button onPress={onGive}>Give 5 minutes</Button>
      <input aria-label="Other minutes" />
    </Popover>
  );
}

/** Resolves once the popover of the page has told that it is open. */
function opened(): Promise<void> {
  return new Promise((resolve) => {
    document
      .querySelector("[popover]")
      ?.addEventListener("toggle", () => resolve(), { once: true });
  });
}

test("a popover gives the focus to the first thing in it", async () => {
  showScreen(<MoreTime />);
  await userEvent.keyboard("{Tab}{Enter}");
  await expect
    .poll(() => document.activeElement?.textContent)
    .toBe("Give 5 minutes");
});

/** platform/staff-interface/accessibility#Hour that is chosen already */
test("a choice gives the focus to what is chosen in it", async () => {
  showScreen(
    <Popover label="08:00">
      <button type="button">07:00</button>
      <button type="button" aria-current="true">
        08:00
      </button>
    </Popover>,
  );
  await userEvent.keyboard("{Tab}{Enter}");
  await expect.poll(() => document.activeElement?.ariaCurrent).toBe("true");
});

/** platform/staff-interface/accessibility#Minutes typed as the choices open */
test("a popover that tells late that it is open leaves the focus with who has gone on", async () => {
  showScreen(<MoreTime />);
  const button = document.querySelector("button");
  button?.focus();
  // It is opened once, so that it holds its fields the second time.
  const told = opened();
  button?.click();
  await told;
  button?.click();
  await drawn();

  const toldAgain = opened();
  button?.focus();
  button?.click();
  // The event is still to come as the person is at the field already.
  const field = document.querySelector("input");
  field?.focus();
  await toldAgain;
  await drawn();
  expect(document.activeElement).toBe(field);
});

/** platform/staff-interface/accessibility#Menu near the end of the screen */
test.for([
  { stands: "beneath", where: "it fits there", top: 300, entries: 5 },
  { stands: "above", where: "it fits there alone", top: 480, entries: 5 },
  { stands: "beside", where: "it fits on neither side", top: 300, entries: 9 },
  {
    stands: "over",
    where: "a phone has no room beside",
    top: 300,
    entries: 9,
    width: 320,
  },
])(
  "a menu stands $stands its button where $where, and is seen whole",
  async ({ stands, top, entries, width = 1024 }) => {
    await page.viewport(width, 600);
    const { host } = showScreen(
      <div
        style={{
          paddingBlockStart: top,
          textAlign: stands === "over" ? "end" : "start",
        }}
      >
        <Popover label="More">
          {Array.from({ length: entries }, (_, index) => (
            <Button key={index} variant="text">
              {`Entry ${String(index)}`}
            </Button>
          ))}
        </Popover>
      </div>,
    );
    const button = host.querySelector("button");
    const menu = host.querySelector("[popover]");
    if (button === null || menu === null) {
      throw new Error("there is no menu");
    }
    button.click();
    await drawn();
    const at = button.getBoundingClientRect();
    const seen = menu.getBoundingClientRect();
    expect({
      beneath: seen.top >= at.bottom,
      above: seen.bottom <= at.top,
      beside: seen.left >= at.right,
    }).toEqual({
      beneath: stands === "beneath",
      above: stands === "above",
      beside: stands === "beside",
    });
    expect(menu.scrollHeight).toBe(menu.clientHeight);
    expect(seen.top).toBeGreaterThanOrEqual(0);
    expect(seen.bottom).toBeLessThanOrEqual(600);
    expect(seen.right).toBeLessThanOrEqual(width);
  },
);

/** The choice of `count` classes, whose button names those chosen. */
function Classes({ count }: { readonly count: number }) {
  const [chosen, setChosen] = useState<readonly string[]>([]);
  return (
    <Popover label={chosen.length === 0 ? "whom" : chosen.join(", ")}>
      <CheckboxGroup
        label="Classes"
        options={Array.from({ length: count }, (_, index) => {
          const name = `X-${String(index + 1)}`;
          return { value: name, label: name };
        })}
        value={chosen}
        onChange={setChosen}
      />
    </Popover>
  );
}

/** platform/staff-interface/accessibility#Classes ticked one after another */
test("a menu stands still while its choices change what its button says, which it says once the menu is closed", async () => {
  await page.viewport(1024, 600);
  const { host } = showScreen(
    <div style={{ paddingBlockStart: 300 }}>
      <Classes count={9} />
    </div>,
  );
  const button = host.querySelector("button");
  button?.click();
  await drawn();
  const last = page.getByRole("checkbox", { name: "X-9" }).element();
  const { left, top } = last.getBoundingClientRect();
  for (const name of ["X-1", "X-2", "X-3"]) {
    await userEvent.click(page.getByRole("checkbox", { name }));
    await drawn();
    expect(last.getBoundingClientRect()).toMatchObject({ left, top });
  }
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => button?.textContent).toBe("X-1, X-2, X-3");
});

/** platform/staff-interface/accessibility#Class ticked at the end of a long list */
test("a menu taller than the window stays where it is scrolled to while something is chosen in it", async () => {
  await page.viewport(1024, 600);
  const { host } = showScreen(<Classes count={24} />);
  host.querySelector("button")?.click();
  await drawn();
  const last = page.getByRole("checkbox", { name: "X-24" });
  const box = last.element();
  box.scrollIntoView();
  const { top } = box.getBoundingClientRect();
  await userEvent.click(last);
  await drawn();
  expect(host.querySelector("input:checked")).toBe(box);
  expect(box.getBoundingClientRect().top).toBe(top);
});

/** platform/staff-interface/actions#Menu gone through by keys pressed at once */
test.for([
  { what: "what has no undo", isFinal: true, given: 0 },
  { what: "a menu", isFinal: false, given: 1 },
])(
  "Enter pressed twice at once on the button that opens $what presses the first of it $given times",
  async ({ isFinal, given }) => {
    let presses = 0;
    showScreen(
      <MoreTime
        isFinal={isFinal}
        onGive={() => {
          presses += 1;
        }}
      />,
    );
    await userEvent.keyboard("{Tab}");
    const start = performance.now();
    pressEnterAt(start);
    await expect
      .poll(() => document.activeElement?.textContent)
      .toBe("Give 5 minutes");
    pressEnterAt(start);
    expect(presses).toBe(given);
    expect(document.querySelector(":popover-open") === null).toBe(!isFinal);
  },
);
