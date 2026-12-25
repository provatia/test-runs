import { nextEvent } from "@provatia/browser-testing/events";
import type { Supports } from "@provatia/kernel-client";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, onTestFinished, test } from "vitest";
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

/** The contrast of two colours as `rgb()` writes them (WCAG 2.2). */
function contrastOf(...colors: readonly [string, string]): number {
  const [lighter = 0, darker = 0] = colors
    .map((color) => {
      const [red = 0, green = 0, blue = 0] = (color.match(/[\d.]+/g) ?? []).map(
        (digits) => {
          const value = Number(digits) / 255;
          return value <= 0.04045
            ? value / 12.92
            : ((value + 0.055) / 1.055) ** 2.4;
        },
      );
      return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    })
    .sort((one, other) => other - one);
  return (lighter + 0.05) / (darker + 0.05);
}

/** player/accessibility#Contrast of the colours offered */
test("the text and the background of each colour offered have a contrast of at least 7:1, whatever variant the page names", async () => {
  const { dataset } = document.documentElement;
  onTestFinished(() => {
    delete dataset["provatiaVariant"];
  });
  for (const variant of ["light", "dark", "high-contrast"]) {
    dataset["provatiaVariant"] = variant;
    const display = await placeDisplay();
    await open(display);
    const samples = [
      ...(display.shadowRoot?.querySelectorAll<HTMLElement>("[data-colors]") ??
        []),
    ].map((sample) => {
      const { color, backgroundColor } = getComputedStyle(sample);
      return {
        colors: sample.dataset["colors"],
        contrast: contrastOf(color, backgroundColor),
      };
    });
    expect(samples.map(({ colors }) => colors)).toEqual([
      "standard",
      "high-contrast",
      "dark",
      "yellow-on-blue",
      "black-on-cream",
    ]);
    for (const { colors, contrast } of samples) {
      expect(contrast, `${String(colors)} in ${variant}`).toBeGreaterThan(7);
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
