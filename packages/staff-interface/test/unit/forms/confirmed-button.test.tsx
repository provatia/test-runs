/** The button of an action that is confirmed, and what it reads once more. */
import { expect, test } from "vitest";
import { page } from "vitest/browser";

import { Notice } from "../../../src/components/index.ts";
import {
  type Confirmation,
  ConfirmedButton,
} from "../../../src/forms/confirmed-button.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { settle, showScreen } from "../../support.tsx";

/** platform/staff-interface/actions#Question corrected while the release is asked about */
test("what a dialog told is read once more as it is confirmed, and asked anew where it has changed", async () => {
  let done = 0;
  const readings: ((now: Confirmation | boolean) => void)[] = [];
  const asking = (told: string): Confirmation => ({
    title: "Send the letter?",
    consequences: (
      <>
        <Notice>{told}</Notice>
        <input aria-label="Reason" />
      </>
    ),
    readAgain: () =>
      new Promise((resolve) => {
        readings.push(resolve);
      }),
  });
  showScreen(
    <ConfirmedButton
      label="Send"
      confirmation={() => asking("To 2 people")}
      onConfirm={() => {
        done += 1;
      }}
    />,
  );
  const dialog = page.getByRole("alertdialog");
  const confirm = dialog.getByRole("button", { name: "Send" });
  const open = async () => {
    await page.getByRole("button", { name: "Send" }).click();
    await expect.element(dialog).toBeVisible();
    settle();
  };

  // Closed while it reads, it does nothing once that is answered.
  await open();
  await confirm.click();
  await dialog.getByRole("button", { name: ENGLISH.cancel }).click();
  readings[0]?.(true);
  await expect.element(dialog).not.toBeInTheDocument();

  // What could not be read is asked about no more, and nothing is done.
  await open();
  await confirm.click();
  readings[1]?.(false);
  await expect.element(dialog).not.toBeInTheDocument();

  await open();
  await dialog.getByRole("textbox").fill("It is due");
  await confirm.click();
  await confirm.click();
  expect(readings).toHaveLength(3);
  readings[2]?.(asking("To 3 people"));
  await expect
    .element(dialog.getByRole("alert"))
    .toHaveTextContent(ENGLISH.changedSince);
  await expect.element(dialog.getByText("To 3 people")).toBeVisible();
  await expect.element(dialog.getByRole("textbox")).toHaveValue("It is due");
  expect(done).toBe(0);

  await confirm.click();
  readings[3]?.(true);
  await expect.element(dialog).not.toBeInTheDocument();
  expect(done).toBe(1);
});

test("the second click of a double click does not confirm what a dialog has just come to ask", async () => {
  let done = 0;
  const asking = (count: number): Confirmation => ({
    title: "Send the letter?",
    consequences: <p>To {count} people</p>,
    readAgain: () => Promise.resolve(count === 4 || asking(count + 1)),
  });
  showScreen(
    <ConfirmedButton
      label="Send"
      confirmation={() => asking(2)}
      onConfirm={() => {
        done += 1;
      }}
    />,
  );
  await page.getByRole("button", { name: "Send" }).click();
  const dialog = page.getByRole("alertdialog");
  const confirm = dialog.getByRole("button", { name: "Send" });
  await expect.element(confirm).toBeVisible();
  settle();
  await confirm.click();
  await expect.element(dialog.getByText("To 3 people")).toBeVisible();

  // The button stands where it stood, now that the dialog is of this height.
  await confirm.dblClick({ delay: 100 });

  await expect.element(dialog.getByText("To 4 people")).toBeVisible();
  expect(done).toBe(0);
  await confirm.click();
  await expect.element(dialog).not.toBeInTheDocument();
  expect(done).toBe(1);
});
