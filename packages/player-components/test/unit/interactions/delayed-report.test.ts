import type { QtiValue } from "@provatia/kernel-client";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import {
  type ProvatiaItem,
  ResponseChangedEvent,
  ResponseDelayedEvent,
} from "../../../src/index.ts";
import { bodyRoot, placeInPage, placeInteraction } from "../../placed-item.ts";

const ESSAY = itemMarkup(
  '<qti-extended-text-interaction response-identifier="RESPONSE"><qti-prompt>Explain why Mars looks red.</qti-prompt></qti-extended-text-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
);

const DRAWING = itemMarkup(
  '<qti-drawing-interaction response-identifier="RESPONSE"><qti-prompt>Draw the path of a ball.</qti-prompt><img src="/test/images/canvas.png" alt="A blank canvas" width="300" height="200"/></qti-drawing-interaction>'.replace(
    "/test/",
    `${location.origin}/test/`,
  ),
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
);

/** The text of each report of the response `item` makes from now on. */
function reportsOf(item: ProvatiaItem): string[] {
  const reports: string[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    const value = event.value as { base: { string: string } | null };
    reports.push(value.base?.string ?? "");
  });
  return reports;
}

/**
 * The field of an extended text placed in the page, its item renderer, and
 * the reports of its response.
 */
async function placeEssay() {
  const { item, component } = await placeInteraction(
    ESSAY,
    "provatia-extended-text-interaction",
  );
  const field = component.shadowRoot?.querySelector("textarea");
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  return { item, field, reports: reportsOf(item) };
}

/** Types `character` at the end of `field`, as a key of the keyboard does. */
function press(field: HTMLTextAreaElement, character: string): void {
  field.value += character;
  field.dispatchEvent(
    new InputEvent("input", {
      inputType: "insertText",
      data: character,
      bubbles: true,
      composed: true,
    }),
  );
}

// The components time their reports by the page's timers alone.
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
});

/** player/rendering#Typing without a pause */
test("200 characters typed at 4 a second are reported every 5 seconds, the last time whole", async () => {
  const { field, reports } = await placeEssay();
  const text = "Iron. ".repeat(34).slice(0, 200);
  for (const character of text) {
    press(field, character);
    vi.advanceTimersByTime(250);
  }
  vi.advanceTimersByTime(1000);
  expect(reports).toHaveLength(10);
  expect(reports[0]).toBe(text.slice(0, 20));
  expect(reports.at(-1)).toBe(text);
});

/** player/rendering#Pause in typing */
test("a response typed is reported once no key follows for a second, and the first key tells that its report is delayed", async () => {
  const { item, field, reports } = await placeEssay();
  let delays = 0;
  item.addEventListener(ResponseDelayedEvent.type, () => {
    delays += 1;
  });
  press(field, "M");
  press(field, "a");
  vi.advanceTimersByTime(999);
  expect(reports).toEqual([]);
  expect(delays).toBe(1);
  vi.advanceTimersByTime(1);
  expect(reports).toEqual(["Ma"]);
  vi.advanceTimersByTime(10_000);
  expect(reports).toEqual(["Ma"]);
  press(field, "r");
  expect(delays).toBe(2);
});

/** player/composition#Text typed as the host leaves the item */
test("text typed is reported at once when the focus leaves the field, when the page is hidden or about to be left, and when the item is asked for its responses", async () => {
  const { item, field, reports } = await placeEssay();
  field.focus();
  press(field, "M");
  field.blur();
  expect(reports).toEqual(["M"]);
  press(field, "a");
  const visibility = vi
    .spyOn(document, "visibilityState", "get")
    .mockReturnValue("hidden");
  document.dispatchEvent(new Event("visibilitychange"));
  visibility.mockRestore();
  expect(reports).toEqual(["M", "Ma"]);
  press(field, "r");
  await item.readResponses();
  expect(reports).toEqual(["M", "Ma", "Mar"]);
  press(field, "s");
  window.dispatchEvent(new Event("beforeunload"));
  expect(reports.at(-1)).toBe("Mars");
  // Nothing is left to report.
  vi.advanceTimersByTime(5000);
  expect(reports).toHaveLength(4);
});

test("text typed is reported before other markup replaces its item and before the item renderer is removed", async () => {
  const { item, field, reports } = await placeEssay();
  press(field, "M");
  item.markup = ESSAY.replace("looks red", "is red");
  await item.updateComplete;
  expect(reports).toEqual(["M"]);
  const replacing = bodyRoot(item)
    .querySelector("provatia-extended-text-interaction")
    ?.shadowRoot?.querySelector("textarea");
  if (!replacing) {
    throw new Error("the extended text shows no field");
  }
  press(replacing, "V");
  item.remove();
  expect(reports).toEqual(["M", "V"]);
  placeInPage(item);
});

/** player/rendering#Suspended while typing */
test("text typed as the item becomes read-only stays in its field, and is reported as any other", async () => {
  const { item, field, reports } = await placeEssay();
  press(field, "M");
  item.readOnly = true;
  await item.updateComplete;
  vi.advanceTimersByTime(1000);
  expect(reports).toEqual(["M"]);
  expect(field.value).toBe("M");
});

test("a response older than what is being typed leaves the field as typed", async () => {
  const { item, field, reports } = await placeEssay();
  press(field, "Mars");
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { base: { string: "M" } },
  };
  item.responses = recorded;
  await item.updateComplete;
  expect(field.value).toBe("Mars");
  vi.advanceTimersByTime(1000);
  expect(reports).toEqual(["Mars"]);
});

/** player/rendering#Line drawn by points */
test("points added to a drawing are recorded once none follows for a second, and at once when their line ends", async () => {
  const { item, component } = await placeInteraction(
    DRAWING,
    "provatia-drawing-interaction",
    { base: location.origin },
  );
  const canvas = component.shadowRoot?.querySelector("canvas");
  if (!canvas) {
    throw new Error("the interaction shows no canvas");
  }
  // A canvas takes a line once its image has loaded.
  await vi.waitFor(() => {
    expect(canvas.hasAttribute("aria-disabled")).toBe(false);
  });
  let records = 0;
  item.addEventListener(ResponseChangedEvent.type, () => {
    records += 1;
  });
  const key = (name: string) => {
    canvas.dispatchEvent(new KeyboardEvent("keydown", { key: name }));
  };
  key(" ");
  key("ArrowLeft");
  key(" ");
  expect(records).toBe(0);
  vi.advanceTimersByTime(1000);
  expect(records).toBe(1);
  key(" ");
  key("Escape");
  expect(records).toBe(2);
  vi.advanceTimersByTime(5000);
  expect(records).toBe(2);
});
