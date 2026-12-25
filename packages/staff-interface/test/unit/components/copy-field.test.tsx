import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { CopyField } from "../../../src/components/copy-field.tsx";
import { showScreen } from "../../support.tsx";

/** The value of the field under test. */
const LINK = "https://exams.example/invitation#org_1_2";

/** Shows the field under test. */
function showField(): HTMLElement {
  return showScreen(
    <CopyField
      label="Invitation link"
      value={LINK}
      copyLabel="Copy the link"
      copiedText="Copied"
      notCopiedText="Not copied. The link is selected: copy it."
      description="The link is not shown again."
    />,
  ).host;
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

test("the value is in a group named by its label and described", () => {
  const group = showField().querySelector('[role="group"]');
  const named = (name: string) =>
    document.getElementById(group?.getAttribute(name) ?? "")?.textContent;
  expect(named("aria-labelledby")).toBe("Invitation link");
  expect(named("aria-describedby")).toBe("The link is not shown again.");
  expect(group?.querySelector("code")?.textContent).toBe(LINK);
});
