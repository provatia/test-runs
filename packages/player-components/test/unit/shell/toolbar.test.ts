import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { type ProvatiaToolbar } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";

/** A toolbar placed in the page, holding a button for each of `names`. */
async function placeToolbar(
  names: readonly string[],
  direction: "ltr" | "rtl" = "ltr",
): Promise<{ toolbar: ProvatiaToolbar; tools: HTMLButtonElement[] }> {
  const toolbar = document.createElement("provatia-toolbar");
  toolbar.dir = direction;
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

test("the toolbar is one stop in the order of focus, at the tool last focused in it", async () => {
  const { tools } = await placeToolbar(["Calculator", "Ruler", "Notes"]);
  expect(tools.map((tool) => tool.tabIndex)).toEqual([0, -1, -1]);
  tools[0]?.focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(focusedElement()).toBe(tools[1]);
  expect(tools.map((tool) => tool.tabIndex)).toEqual([-1, 0, -1]);
  const after = document.createElement("button");
  after.textContent = "Next";
  placeInPage(after);
  await userEvent.tab();
  expect(focusedElement()).toBe(after);
  await userEvent.tab({ shift: true });
  expect(focusedElement()).toBe(tools[1]);
});

test("the arrow keys move the focus among the tools, wrapping around, and Home and End to the first and the last", async () => {
  const { tools } = await placeToolbar(["Calculator", "Ruler", "Notes"]);
  tools[0]?.focus();
  await userEvent.keyboard("{ArrowLeft}");
  expect(focusedElement()).toBe(tools[2]);
  await userEvent.keyboard("{ArrowRight}");
  expect(focusedElement()).toBe(tools[0]);
  await userEvent.keyboard("{End}");
  expect(focusedElement()).toBe(tools[2]);
  await userEvent.keyboard("{Home}");
  expect(focusedElement()).toBe(tools[0]);
});

test("the arrow keys, Home, and End move the caret of a text field in the toolbar, not the focus", async () => {
  const { toolbar, tools } = await placeToolbar(["Calculator"]);
  const notes = document.createElement("input");
  notes.value = "Mars";
  toolbar.append(notes);
  await expect.poll(() => notes.tabIndex).toBe(-1);
  notes.focus();
  notes.setSelectionRange(4, 4);
  await userEvent.keyboard("{ArrowLeft}");
  expect(focusedElement()).toBe(notes);
  expect(notes.selectionStart).toBe(3);
  // Left to the field, whose caret Home does not move in every browser.
  const taken: boolean[] = [];
  toolbar.addEventListener("keydown", (event) => {
    taken.push(event.defaultPrevented);
  });
  await userEvent.keyboard("{Home}{End}");
  expect(focusedElement()).toBe(notes);
  expect(taken).toEqual([false, false]);
  tools[0]?.focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(focusedElement()).toBe(notes);
});

test("in text written right to left, the left arrow moves the focus to the next tool", async () => {
  const { tools } = await placeToolbar(["Calculator", "Ruler"], "rtl");
  tools[0]?.focus();
  await userEvent.keyboard("{ArrowLeft}");
  expect(focusedElement()).toBe(tools[1]);
});

test("the toolbar is named by the locale, marked with its language", async () => {
  const { toolbar } = await placeToolbar(["Calculator"]);
  toolbar.locale = INDONESIAN;
  await toolbar.updateComplete;
  const bar = toolbar.shadowRoot?.querySelector('[role="toolbar"]');
  expect(bar?.getAttribute("aria-label")).toBe(
    INDONESIAN.strings.toolbar.label,
  );
  expect(bar?.getAttribute("lang")).toBe(INDONESIAN.language);
});

test("a toolbar without a control shows nothing, and shows the controls placed in it later", async () => {
  const { toolbar } = await placeToolbar([]);
  const bar = toolbar.shadowRoot?.querySelector('[role="toolbar"]');
  await expect.poll(() => bar?.checkVisibility()).toBe(false);
  toolbar.append(document.createElement("button"));
  await expect.poll(() => bar?.checkVisibility()).toBe(true);
});
