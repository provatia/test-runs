import { contrastOf } from "@provatia/browser-testing/contrast";
import { nextEvent } from "@provatia/browser-testing/events";
import type { Supports } from "@provatia/kernel-client";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { DisplayOffer } from "../../../src/accessibility/display-offer.ts";
import { initialSupports } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import {
  ChooseDisplayEvent,
  type ProvatiaDisplay,
} from "../../../src/shell/display.ts";
import "../../../src/shell/toolbar.ts";
import { partOf, placeInPage } from "../../placed-item.ts";

/** The button that opens `display`. */
function controlOf(display: ProvatiaDisplay): HTMLElement | undefined {
  return (
    display.shadowRoot?.querySelector<HTMLElement>('[part="open"]') ?? undefined
  );
}

/**
 * The control of a candidate whose PNP document holds `pnp` and offers
 * `offered`, placed in the page, which applies each choice as a host does.
 */
async function placeDisplay(
  offered: readonly string[] = ["text-appearance"],
  pnp = "<text-appearance><letter-spacing>2</letter-spacing></text-appearance>",
): Promise<ProvatiaDisplay> {
  const supports: Supports = { active: [], offered, prohibited: [] };
  const { document: read } = initialSupports(supports, pnpDocument(pnp));
  const display = document.createElement("provatia-display");
  display.offer = new DisplayOffer(supports, read);
  display.addEventListener(ChooseDisplayEvent.type, ({ choice }) => {
    display.choice = choice;
  });
  placeInPage(display);
  await expect.poll(() => controlOf(display)).toBeDefined();
  return display;
}

function isOpen(display: ProvatiaDisplay): boolean {
  return partOf(display, "dialog", "dialog").matches(":modal");
}

/** Opens `display`, once the code of its choices has loaded. */
async function open(display: ProvatiaDisplay): Promise<void> {
  controlOf(display)?.click();
  await expect
    .poll(() => display.shadowRoot?.activeElement?.localName)
    .toBe("input");
}

/** Settles once the next press is no second one of a double click. */
async function notDoubleClicked(): Promise<void> {
  await new Promise((passed) => {
    setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
  });
}

/** The names of the choices of `display`, a list for each of its groups. */
function choicesOf(display: ProvatiaDisplay): string[][] {
  return [...(display.shadowRoot?.querySelectorAll("fieldset") ?? [])].map(
    (group) =>
      [...group.querySelectorAll("label")].map(({ textContent }) =>
        textContent.replace("Aa", "").trim(),
      ),
  );
}

test("the control opens on what is chosen, and stays open as each choice is asked of the host", async () => {
  const display = await placeDisplay();
  expect(controlOf(display)?.textContent.trim()).toBe("Display");
  expect(controlOf(display)?.getAttribute("aria-haspopup")).toBe("dialog");
  await open(display);
  expect(isOpen(display)).toBe(true);
  expect(choicesOf(display)).toEqual([
    ["100%", "125%", "150%", "200%"],
    ["Standard", "High contrast", "Dark", "Yellow on blue", "Black on cream"],
    ["Standard", "Your font"],
  ]);
  const chosen = nextEvent<ChooseDisplayEvent>(
    display,
    ChooseDisplayEvent.type,
  );
  await userEvent.keyboard("{ArrowRight}");
  expect((await chosen).choice).toEqual({
    size: 1.25,
    colors: "standard",
    isOwnLettering: false,
  });
  await display.updateComplete;
  await userEvent.keyboard("{Tab}{ArrowDown}{Tab}{ArrowDown}");
  expect(display.choice).toEqual({
    size: 1.25,
    colors: "high-contrast",
    isOwnLettering: true,
  });
  expect(isOpen(display)).toBe(true);
});

/** player/accessibility#Display closed */
test("Escape, the button of the control, and a press beside it close it, and give the focus back to what opened it", async () => {
  const display = await placeDisplay();
  for (const [name, close] of [
    ["Escape", () => userEvent.keyboard("{Escape}")],
    ["Close", () => userEvent.click(partOf(display, '[part="close"]', "way"))],
    [
      "a press beside it",
      async () => {
        await notDoubleClicked();
        // On a phone held upright it stands at the foot.
        const { top } = partOf(
          display,
          "dialog",
          "dialog",
        ).getBoundingClientRect();
        await userEvent.click(document.documentElement, {
          position: { x: 10, y: top - 10 },
          force: true,
        });
      },
    ],
  ] as const) {
    await open(display);
    await userEvent.keyboard("{ArrowRight}");
    const { choice } = display;
    await close();
    await expect.poll(() => isOpen(display), { message: name }).toBe(false);
    expect(display.shadowRoot?.activeElement, name).toBe(controlOf(display));
    expect(display.choice, name).toBe(choice);
  }
});

test("the second press of a double click on the control leaves it open", async () => {
  const display = await placeDisplay();
  await open(display);
  await userEvent.keyboard("{Escape}");
  const control = controlOf(display);
  if (control === undefined) {
    throw new Error("the control shows no button");
  }
  await userEvent.dblClick(control);
  await expect.poll(() => isOpen(display)).toBe(true);
  await notDoubleClicked();
  expect(isOpen(display)).toBe(true);
});

test("where no question is shown the control offers the colours alone", async () => {
  const display = await placeDisplay();
  display.isQuestionShown = false;
  await open(display);
  expect(choicesOf(display).map(([first]) => first)).toEqual(["Standard"]);
  expect(choicesOf(display)[0]).toContain("Yellow on blue");
});

/** player/accessibility#Contrast of the colours offered */
test("the colours offered have a contrast of at least 7:1 whatever variant the page around the control names, and the standard ones are those of the page", async () => {
  for (const variant of ["light", "dark", "high-contrast"]) {
    const page = document.createElement("div");
    page.dataset["provatiaVariant"] = variant;
    page.style.color = "var(--provatia-semantic-color-text-default)";
    page.style.background = "var(--provatia-semantic-color-surface-default)";
    placeInPage(page);
    const display = await placeDisplay();
    page.append(display);
    await open(display);
    const samples = [
      ...(display.shadowRoot?.querySelectorAll<HTMLElement>("[data-colors]") ??
        []),
    ].map((sample) => {
      const { color, backgroundColor } = getComputedStyle(sample);
      return {
        colors: sample.dataset["colors"],
        drawn: [color, backgroundColor] as const,
      };
    });
    expect(samples.map(({ colors }) => colors)).toEqual([
      "standard",
      "high-contrast",
      "dark",
      "yellow-on-blue",
      "black-on-cream",
    ]);
    const { color, backgroundColor } = getComputedStyle(page);
    expect(samples[0]?.drawn, variant).toEqual([color, backgroundColor]);
    for (const { colors, drawn } of samples) {
      expect(
        contrastOf(...drawn),
        `${String(colors)} in ${variant}`,
      ).toBeGreaterThan(7);
    }
    display.remove();
  }
});

test("the arrow keys choose within the control, and leave the toolbar around it as it is", async () => {
  const toolbar = document.createElement("provatia-toolbar");
  const display = await placeDisplay();
  const other = document.createElement("button");
  other.textContent = "Highlight";
  toolbar.append(display, other);
  placeInPage(toolbar);
  await toolbar.updateComplete;
  await open(display);
  await userEvent.keyboard("{ArrowRight}{ArrowRight}");
  expect(display.choice?.size).toBe(1.5);
  await userEvent.keyboard("{Escape}{ArrowRight}");
  expect(document.activeElement).toBe(other);
});

test("the control is in the words and the language of its locale", async () => {
  const display = await placeDisplay();
  display.locale = INDONESIAN;
  await expect
    .poll(() => controlOf(display)?.textContent.trim())
    .toBe("Tampilan");
  expect(controlOf(display)?.lang).toBe("id");
  await open(display);
  expect(choicesOf(display)).toEqual([
    ["100%", "125%", "150%", "200%"],
    [
      "Standar",
      "Kontras tinggi",
      "Gelap",
      "Kuning di atas biru",
      "Hitam di atas krem",
    ],
    ["Standar", "Huruf Anda"],
  ]);
});

test("a control taken from the page while it stands open is closed where it comes back", async () => {
  const display = await placeDisplay();
  await open(display);
  display.remove();
  document.body.append(display);
  expect(partOf(display, "dialog", "dialog").hasAttribute("open")).toBe(false);
});
