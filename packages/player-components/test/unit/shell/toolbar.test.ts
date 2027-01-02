import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { snapshotAt } from "../../../samples/attempts.ts";
import { type ProvatiaToolbar } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import "../../../src/shell/breaks.ts";
import { placeInPage } from "../../placed-item.ts";

/** A toolbar placed in the page, holding a button for each of `names`. */
async function placeToolbar(
  names: readonly string[],
): Promise<{ toolbar: ProvatiaToolbar; tools: HTMLButtonElement[] }> {
  const toolbar = document.createElement("provatia-toolbar");
  const tools = names.map((name) => {
    const button = document.createElement("button");
    button.textContent = name;
    return button;
  });
  toolbar.append(...tools);
  placeInPage(toolbar);
  await toolbar.updateComplete;
  return { toolbar, tools };
}

/** player/accessibility#Tools by Tab */
test("Tab leads to each tool of the toolbar, and back", async () => {
  const { toolbar, tools } = await placeToolbar(["Calculator", "Ruler"]);
  const control = document.createElement("provatia-break-control");
  control.locale = toolbar.locale;
  control.snapshot = snapshotAt("I1", {
    breaks: { state: "none", secondsLeft: 600 },
  });
  toolbar.append(control);
  await control.updateComplete;
  for (const tool of [...tools, control]) {
    await userEvent.tab();
    expect(document.activeElement).toBe(tool);
  }
  await userEvent.tab({ shift: true });
  expect(document.activeElement).toBe(tools[1]);
});

test("the toolbar is named by the locale, marked with its language", async () => {
  const { toolbar } = await placeToolbar(["Calculator"]);
  toolbar.locale = INDONESIAN;
  await toolbar.updateComplete;
  const bar = toolbar.shadowRoot?.querySelector('[role="group"]');
  expect(bar?.getAttribute("aria-label")).toBe(
    INDONESIAN.strings.toolbar.label,
  );
  expect(bar?.getAttribute("lang")).toBe(INDONESIAN.language);
});

test("a toolbar without a control shows nothing, and shows the controls placed in it later", async () => {
  const { toolbar } = await placeToolbar([]);
  const bar = toolbar.shadowRoot?.querySelector('[role="group"]');
  await expect.poll(() => bar?.checkVisibility()).toBe(false);
  toolbar.append(document.createElement("button"));
  await expect.poll(() => bar?.checkVisibility()).toBe(true);
});
