import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { activated, pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import { SubmitItemEvent } from "@provatia/player-components";
import { expect, onTestFinished, test } from "vitest";
import { page } from "vitest/browser";

import "../../src/index.ts";
import {
  askForCheck,
  chooseDisplay,
  interceptRequests,
  isForItem,
  openPlayer,
} from "./placed-player.ts";

/** The regions of the complete player, each a named slot and a part. */
const REGIONS = [
  "header",
  "saves",
  "timers",
  "toolbar",
  "item",
  "notices",
  "navigation",
  "footer",
  "dialogs",
] as const;

/**
 * The modal feedback the stand-in adds to the item the kernel presents,
 * whose items have none.
 */
const MODAL_FEEDBACK =
  '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="units" title="Units"><qti-content-body><p>Mars is the red planet.</p></qti-content-body></qti-modal-feedback>';

/**
 * Has the kernel's item view, until the test finishes, present its item with
 * `feedback`, and hold what `change` does.
 */
function addModalFeedback(
  feedback = MODAL_FEEDBACK,
  change: object = {},
): void {
  interceptRequests(isForItem, async (send) => {
    const view = (await (await send()).json()) as { markup: string };
    return jsonResponse({
      ...view,
      ...change,
      markup: view.markup.replace(
        "</qti-assessment-item>",
        `${feedback}</qti-assessment-item>`,
      ),
    });
  });
}

/**
 * player/composition#Host header
 * player/composition#Region styled through its part
 */
test.for(REGIONS)(
  "the %s region shows the element the host assigns to its slot in place of its own, and takes the host's style through its part",
  async (region) => {
    const style = document.createElement("style");
    style.textContent = `provatia-player::part(${region}) { background: rgb(0, 51, 102); }`;
    document.head.append(style);
    onTestFinished(() => style.remove());
    const element = await openPlayer(PLANETS);
    const own = document.createElement("div");
    own.slot = region;
    own.textContent = `The host's ${region}`;
    element.append(own);
    await whenShown(element, "provatia-item");
    const slot = findThroughShadowRoots(
      element,
      `slot[name="${region}"]`,
    ) as HTMLSlotElement;
    expect(slot.assignedElements()).toEqual([own]);
    await expect.poll(() => own.checkVisibility()).toBe(true);
    for (const fallback of slot.children) {
      expect((fallback as HTMLElement).checkVisibility()).toBe(false);
    }
    // A host that fills a region takes nothing from the others.
    const indicator = element.shadowRoot?.querySelector(
      "provatia-save-indicator",
    );
    expect(indicator?.checkVisibility()).toBe(region !== "saves");
    const part = element.shadowRoot?.querySelector(`[part="${region}"]`);
    expect(
      part == null ? undefined : getComputedStyle(part).backgroundColor,
    ).toBe("rgb(0, 51, 102)");
  },
);

/**
 * player/composition#Host header
 * player/composition#Region styled through its part
 */
test("the check region shows the element the host assigns to its slot in place of the page before the end, and takes the host's style through its part", async () => {
  const style = document.createElement("style");
  style.textContent =
    "provatia-player::part(check) { background: rgb(0, 51, 102); }";
  document.head.append(style);
  onTestFinished(() => style.remove());
  const element = await openPlayer(PLANETS);
  const own = document.createElement("div");
  own.slot = "check";
  own.textContent = "The host's check";
  element.append(own);
  await whenShown(element, "provatia-item");
  await askForCheck(element);
  await expect.poll(() => own.checkVisibility()).toBe(true);
  const slot = findThroughShadowRoots(
    element,
    'slot[name="check"]',
  ) as HTMLSlotElement;
  expect(slot.assignedElements()).toEqual([own]);
  const part = element.shadowRoot?.querySelector('[part="check"]');
  expect(
    part == null ? undefined : getComputedStyle(part).backgroundColor,
  ).toBe("rgb(0, 51, 102)");
});

/** player/composition#Modal feedback in the dialogs region */
test("the modal feedback of the item on screen is a dialog of the dialogs region, which an element the host assigns replaces", async () => {
  addModalFeedback();
  const element = await openPlayer(PLANETS);
  await whenShown(element, "[data-choice-identifier]");
  const region = element.shadowRoot?.querySelector('[part="dialogs"]');
  const feedback = region?.querySelector("provatia-modal-feedback");
  await expect
    .poll(() =>
      feedback?.shadowRoot
        ?.querySelector('dialog[part="feedback"]')
        ?.matches(":modal"),
    )
    .toBe(true);
  expect(
    findThroughShadowRoots(element, "provatia-item")?.shadowRoot?.querySelector(
      "provatia-modal-feedback",
    ),
  ).toBeNull();
  const own = document.createElement("div");
  own.slot = "dialogs";
  own.textContent = "The host's dialogs";
  element.append(own);
  await expect.poll(() => feedback?.checkVisibility()).toBe(false);
  expect(own.checkVisibility()).toBe(true);
});

test("the feedback that the kernel gives again after another submission opens again", async () => {
  addModalFeedback();
  const element = await openPlayer(PLANETS);
  const item = await whenShown(element, "provatia-item");
  const dialog = await whenShown(element, 'dialog[part="feedback"]');
  await expect.poll(() => dialog.matches(":modal")).toBe(true);
  (await whenShown(element, '[part="feedback-close"]')).click();
  expect(dialog.matches(":modal")).toBe(false);
  item.dispatchEvent(new SubmitItemEvent());
  await expect.poll(() => dialog.matches(":modal")).toBe(true);
});

/**
 * player/accessibility#Catalog support in modal feedback
 * player/accessibility#Text appearance of components and modal feedback
 * player/accessibility#Colours around the question
 */
test("the modal feedback of the dialogs region presents the item's catalog cards and the presentation the supports ask for", async () => {
  addModalFeedback(
    '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="units"><qti-content-body><p><span data-catalog-idref="red">Mars</span> is the red planet.</p></qti-content-body></qti-modal-feedback>',
    {
      catalog_cards: [
        {
          document: { kind: "item" },
          catalog: "red",
          card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>Red is the colour of rust.</qti-html-content></qti-card>',
        },
      ],
    },
  );
  const element = await openPlayer(PLANETS, {
    pnpDocument: pnpDocument(
      "<linguistic-guidance/><text-appearance><font-size>18</font-size><font-color>#FFFF00</font-color><background-color>#000000</background-color></text-appearance><activate-at-initialization-set><linguistic-guidance/><text-appearance/></activate-at-initialization-set>",
    ),
  });
  await whenShown(element, "[data-choice-identifier]");
  const feedback = element.shadowRoot
    ?.querySelector('[part="dialogs"]')
    ?.querySelector("provatia-modal-feedback");
  if (!feedback) {
    throw new Error("the dialogs region shows no modal feedback");
  }
  await expect
    .poll(async () => {
      await feedback.updateComplete;
      return findThroughShadowRoots(
        feedback,
        "[data-provatia-card]",
      )?.textContent.trim();
    })
    .toBe("Red is the colour of rust.");
  const dialog = feedback.shadowRoot?.querySelector('dialog[part="feedback"]');
  if (!dialog) {
    throw new Error("the modal feedback of the dialogs region shows no dialog");
  }
  const style = getComputedStyle(dialog);
  // 1.5 times the default size of 16 CSS pixels.
  expect(style.fontSize).toBe("24px");
  expect(style.color).toBe("rgb(255, 255, 0)");
  expect(style.backgroundColor).toBe("rgb(0, 0, 0)");
  await expect
    .poll(() => getComputedStyle(element).backgroundColor)
    .toBe("rgb(0, 0, 0)");
  expect(getComputedStyle(element).color).toBe("rgb(255, 255, 0)");
});

/** player/shell#Tools on the page before the end */
test("the page before the end offers only the tools that act there, and the question all of them again", async () => {
  const element = await openPlayer(PLANETS, {
    pnpDocument: pnpDocument(
      "<text-appearance><font-size>14</font-size></text-appearance><line-reader/><activate-as-option-set><text-appearance/><line-reader/></activate-as-option-set>",
    ),
  });
  const tools = () =>
    [
      ...(element.shadowRoot?.querySelectorAll<HTMLElement>(
        "provatia-toolbar > :not(slot)",
      ) ?? []),
    ].map((tool) =>
      (tool.shadowRoot?.querySelector("button") ?? tool).textContent.trim(),
    );
  /** The names of what "Display" offers to choose. */
  const offered = async () => {
    await chooseDisplay(element);
    const display = await whenShown(element, "provatia-display");
    const names = [
      ...(display.shadowRoot?.querySelectorAll("legend") ?? []),
    ].map(({ textContent }) => textContent);
    (await whenShown(display, '[part="close"]')).click();
    return names;
  };
  await whenShown(element, "[data-choice-identifier]");
  await expect.poll(tools).toEqual(["Highlight", "Display", "Line reader"]);
  expect(await offered()).toEqual(["Size", "Colours"]);
  await askForCheck(element);
  await expect.poll(tools).toEqual(["Display"]);
  expect(await offered()).toEqual(["Colours"]);
  (await whenShown(element, '[part="back"]')).click();
  await expect.poll(tools).toEqual(["Highlight", "Display", "Line reader"]);
});

/** player/shell#Wide and narrow screen */
test("the tools come before what is saved and the time where all have room on a line, and after them where they have not", async () => {
  await page.viewport(1280, 720);
  onTestFinished(() => page.viewport(1280, 720));
  const element = await openPlayer(PLANETS);
  const tools = await whenShown(element, "provatia-toolbar");
  const states = await whenShown(element, "provatia-save-indicator");
  const areToolsFirst = () =>
    (tools.compareDocumentPosition(states) &
      Node.DOCUMENT_POSITION_FOLLOWING) !==
    0;
  const box = (region: string) =>
    element.shadowRoot
      ?.querySelector(`[part="${region}"]`)
      ?.getBoundingClientRect() ?? new DOMRect();
  expect(areToolsFirst()).toBe(true);
  expect(box("saves").top).toBeLessThan(box("toolbar").bottom);
  await page.viewport(320, 640);
  await expect.poll(areToolsFirst).toBe(false);
  expect(box("saves").bottom).toBeLessThanOrEqual(box("toolbar").top);
  expect(states.isConnected).toBe(true);
});

/** player/shell#Tools that scroll past the save state */
test.for([320, 1280])(
  "on a screen %i pixels wide, nothing that scrolls with the question covers what is saved and the time",
  async (width) => {
    await page.viewport(width, 640);
    onTestFinished(() => page.viewport(1280, 720));
    const element = await openPlayer(PLANETS, {
      pnpDocument: pnpDocument(activated("calculator-on-screen")),
    });
    const calculator = document.createElement("div");
    calculator.slot = "tool-calculator";
    calculator.style.height = "100px";
    element.append(calculator);
    element.style.minHeight = "1500px";
    await expect.poll(() => calculator.checkVisibility()).toBe(true);
    const states = await whenShown(element, ".states");
    const passed = calculator.getBoundingClientRect().bottom;
    expect(passed).toBeGreaterThan(states.getBoundingClientRect().bottom);
    onTestFinished(() => window.scrollTo(0, 0));
    for (let top = 0; top <= passed; top += 10) {
      window.scrollTo(0, top);
      const box = states.getBoundingClientRect();
      const seen = element.shadowRoot?.elementFromPoint(
        box.left + box.width / 2,
        box.top + box.height / 2,
      );
      expect(states.contains(seen ?? null), `scrolled by ${top}`).toBe(true);
    }
  },
);
