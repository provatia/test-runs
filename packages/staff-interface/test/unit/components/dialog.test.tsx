import { pressEnterAt } from "@provatia/browser-testing/keys";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { useState } from "react";
import { beforeEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { Button } from "../../../src/components/button.tsx";
import { Dialog } from "../../../src/components/dialog.tsx";
import { drawn, settle, showScreen } from "../../support.tsx";

/** The answers given to the dialog of the page, in order. */
let answers: string[];

beforeEach(() => {
  answers = [];
});

/** A button that opens a dialog, which closes once it is answered. */
function Release() {
  const [isReleasing, setIsReleasing] = useState(false);
  const answer = (given: string) => {
    answers.push(given);
    setIsReleasing(false);
  };
  return (
    <>
      <Button onPress={() => setIsReleasing(true)}>Release results</Button>
      {isReleasing ? (
        <Dialog
          title="Release the results of Algebra 1?"
          confirmLabel="Release 29 results"
          onConfirm={() => answer("confirmed")}
          cancelLabel="Cancel"
          onCancel={() => answer("cancelled")}
        >
          A release cannot be withdrawn.
        </Dialog>
      ) : null}
    </>
  );
}

/** The dialog of the page, if one is open. */
function openDialog(): Element | null {
  return document.querySelector('[role="alertdialog"]');
}

/** The text of the control that has the focus. */
function focused(): string | null | undefined {
  return document.activeElement?.textContent;
}

test("the keyboard opens a dialog on its button that cancels, and returns to the control that opened it", async () => {
  showScreen(<Release />);
  await userEvent.keyboard("{Tab}{Enter}");
  expect(focused()).toBe("Cancel");
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  expect(focused()).toBe("Release 29 results");
  await userEvent.keyboard("{Tab}");
  expect(focused()).toBe("Cancel");
  await userEvent.keyboard("{Enter}");
  expect(answers).toEqual(["cancelled"]);
  expect(openDialog()).toBeNull();
  await expect.poll(focused).toBe("Release results");
});

test("only a press of its first button confirms a dialog, Escape cancels it, and a press outside it does nothing", async () => {
  showScreen(<Release />);
  await userEvent.keyboard("{Tab}{Enter}{Escape}");
  expect(answers).toEqual(["cancelled"]);
  expect(openDialog()).toBeNull();
  await expect.poll(focused).toBe("Release results");
  // Another key goes before it, or it is the second of two presses.
  await userEvent.keyboard("{Shift}{Enter}");
  await userEvent.click(document.documentElement, {
    position: { x: 1, y: 1 },
  });
  expect(openDialog()).not.toBeNull();
  // The page beneath takes no focus.
  document.querySelector<HTMLElement>("body button")?.focus();
  expect(openDialog()?.contains(document.activeElement)).toBe(true);
  await userEvent.keyboard("{Tab}");
  expect(focused()).toBe("Release 29 results");
  await userEvent.keyboard("{Enter}");
  expect(answers).toEqual(["cancelled", "confirmed"]);
  expect(openDialog()).toBeNull();
});

test("a dialog is named by its title and described by what the action does", async () => {
  showScreen(<Release />);
  await userEvent.keyboard("{Tab}{Enter}");
  const text = (attribute: string) =>
    document.getElementById(openDialog()?.getAttribute(attribute) ?? "")
      ?.textContent;
  expect(text("aria-labelledby")).toBe("Release the results of Algebra 1?");
  expect(text("aria-describedby")).toBe("A release cannot be withdrawn.");
});

test("the second of two presses that opened a dialog answers nothing, though its button has come to stand there", async () => {
  showScreen(<Release />);
  await userEvent.keyboard("{Tab}{Enter}");
  const confirm = openDialog()?.querySelector("button");
  const press = () =>
    confirm?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, detail: 1 }),
    );
  press();
  expect(answers).toEqual([]);
  settle();
  press();
  expect(answers).toEqual(["confirmed"]);
});

/** platform/staff-interface/actions#Dialog closed by a double click */
test("a double click on the answer of a dialog presses nothing that lies beneath it", async () => {
  let pressed = 0;
  showScreen(
    <>
      <Release />
      <button
        type="button"
        style={{ position: "fixed", inset: 0 }}
        onClick={() => {
          pressed += 1;
        }}
      >
        Beneath
      </button>
    </>,
  );
  await userEvent.keyboard("{Tab}{Enter}");
  settle();
  const cancel = openDialog()?.querySelector("button:last-of-type");
  if (!cancel) {
    throw new Error("the dialog offers no answer");
  }
  await userEvent.dblClick(cancel);
  expect(answers).toEqual(["cancelled"]);
  expect(openDialog()).toBeNull();
  expect(pressed).toBe(0);
});

/** platform/staff-interface/actions#Dialog opened by a key pressed twice */
test("the second of two presses of a key that opened a dialog does not answer it, nor a key held down, nor does the second of two that answered it open it again", async () => {
  showScreen(<Release />);
  await userEvent.keyboard("{Tab}");
  const start = performance.now();
  pressEnterAt(start);
  await expect.poll(focused).toBe("Cancel");
  pressEnterAt(start + DOUBLE_CLICK_MILLISECONDS);
  const later = performance.now() + DOUBLE_CLICK_MILLISECONDS + 1;
  pressEnterAt(later, true);
  expect(answers).toEqual([]);

  pressEnterAt(later);
  expect(answers).toEqual(["cancelled"]);
  await expect.poll(focused).toBe("Release results");
  pressEnterAt(start);
  await drawn();
  expect(openDialog()).toBeNull();
});

/** platform/staff-interface/actions#Control reached by the Tab key */
test("a key acts at once on what the Tab key has reached in a dialog, and after another key", async () => {
  showScreen(<Release />);
  await userEvent.keyboard("{Tab}");
  const start = performance.now();
  pressEnterAt(start);
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  expect(focused()).toBe("Release 29 results");
  pressEnterAt(start);
  expect(answers).toEqual(["confirmed"]);

  await expect.poll(focused).toBe("Release results");
  await userEvent.keyboard("{ArrowDown}");
  pressEnterAt(start);
  await expect.poll(openDialog).not.toBeNull();
});

test("a key acts at once on what is focused once a dialog that a pointer opened has closed", async () => {
  showScreen(<Release />);
  const opener = document.querySelector("button");
  opener?.click();
  await expect.poll(focused).toBe("Cancel");
  document.querySelector<HTMLElement>("dialog button:last-of-type")?.click();
  await expect.poll(openDialog).toBeNull();
  expect(document.activeElement).toBe(document.body);
  opener?.focus();
  pressEnterAt(performance.now());
  await expect.poll(openDialog).not.toBeNull();
});
