import { pressEnterAt } from "@provatia/browser-testing/keys";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { Button, Popover } from "../../src/components/index.ts";
import { drawn, showScreen } from "../support.tsx";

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
    document.querySelector("[popover]")?.addEventListener(
      "toggle",
      () => {
        resolve();
      },
      { once: true },
    );
  });
}

test("a popover gives the focus to the first thing in it", async () => {
  showScreen(<MoreTime />);
  await userEvent.keyboard("{Tab}{Enter}");
  await expect
    .poll(() => document.activeElement?.textContent)
    .toBe("Give 5 minutes");
});

/** platform/staff-interface#Minutes typed as the choices open */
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

/** platform/staff-interface#Menu gone through by keys pressed at once */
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
