import type { ReactNode } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { CopyField } from "../../../src/components/copy-field.tsx";
import { showScreen } from "../../support.tsx";

/** The value of the field under test. */
const LINK = "https://exams.example/invitation#org_1_2";

/** The field under test, of `value`. */
function field(value: string): ReactNode {
  return (
    <CopyField
      label="Invitation link"
      value={value}
      copyLabel="Copy the link"
      copiedText="Copied"
      notCopiedText="Not copied. The link is selected: copy it."
      description="The link is not shown again."
    />
  );
}

/** Shows the field under test. */
function showField(): HTMLElement {
  return showScreen(field(LINK)).host;
}

/** What the field in `host` says, once it says anything. */
async function said(host: HTMLElement): Promise<string | null | undefined> {
  const status = host.querySelector('[role="status"]');
  await expect.poll(() => status?.textContent).not.toBe("");
  return status?.textContent;
}

afterEach(() => {
  vi.restoreAllMocks();
});

test("the button puts the value on the clipboard and says so", async () => {
  const written = vi
    .spyOn(navigator.clipboard, "writeText")
    .mockResolvedValue(undefined);
  const host = showField();
  await userEvent.keyboard("{Tab}{Enter}");
  expect(await said(host)).toBe("Copied");
  expect(written).toHaveBeenCalledWith(LINK);
});

test("a value the browser does not copy is selected, and said to be", async () => {
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(
    new DOMException("refused", "NotAllowedError"),
  );
  const host = showField();
  await userEvent.keyboard("{Tab}{Enter}");
  expect(await said(host)).toBe("Not copied. The link is selected: copy it.");
  expect(getSelection()?.toString()).toBe(LINK);
});

/** platform/staff-interface/actions#Another link in the place of one copied */
test("a value that takes the place of the one copied is not said to be copied", async () => {
  vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  const { host, show } = showScreen(field(LINK));
  await userEvent.keyboard("{Tab}{Enter}");
  expect(await said(host)).toBe("Copied");
  show(field("https://exams.example/invitation#org_1_3"));
  expect(host.querySelector('[role="status"]')?.textContent).toBe("");
});

test("a second copy is said again, once it is done", async () => {
  let finish = (): void => undefined;
  const written = vi
    .spyOn(navigator.clipboard, "writeText")
    .mockResolvedValueOnce(undefined)
    .mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
  const host = showField();
  await userEvent.keyboard("{Tab}{Enter}");
  expect(await said(host)).toBe("Copied");
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => written.mock.calls.length).toBe(2);
  expect(host.querySelector('[role="status"]')?.textContent).toBe("");
  finish();
  expect(await said(host)).toBe("Copied");
});

test("the value is in a group named by its label and described", () => {
  const group = showField().querySelector('[role="group"]');
  const named = (name: string) =>
    document.getElementById(group?.getAttribute(name) ?? "")?.textContent;
  expect(named("aria-labelledby")).toBe("Invitation link");
  expect(named("aria-describedby")).toBe("The link is not shown again.");
  expect(group?.querySelector("code")?.textContent).toBe(LINK);
});
