/** What the interactions show where the content gives a question a background. */
import { contrastOf } from "@provatia/browser-testing/contrast";
import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { bodyRoot, placeInteraction } from "../../placed-item.ts";

/** The stylesheet of the content. */
const BACKDROP = ".backdrop { background: rgb(10, 12, 32); color: white; }";

const PICTURE =
  '<img src="/test/images/canvas.png" alt="An orbit" width="300" height="200"/>';

/** Each interaction, with an answer where one shows text of its own. */
const INTERACTIONS = `<div class="backdrop">
  <p>Text of the question.</p>
  <div class="qti-well"><p>Text in a well.</p></div>
  <pre>${"A line that is wider than its column. ".repeat(20)}</pre>
  <qti-choice-interaction response-identifier="CHOICE" max-choices="1" min-choices="1"><qti-prompt>Which?</qti-prompt><qti-simple-choice identifier="A">Venus</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice></qti-choice-interaction>
  <qti-choice-interaction class="qti-input-control-hidden" response-identifier="CLEARED" max-choices="1"><qti-simple-choice identifier="A">Venus</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice></qti-choice-interaction>
  <qti-extended-text-interaction class="qti-counter-down" response-identifier="ESSAY" expected-length="40"><qti-prompt>Write.</qti-prompt></qti-extended-text-interaction>
  <p>A <qti-text-entry-interaction response-identifier="ENTRY"/> and <qti-inline-choice-interaction response-identifier="INLINE"><qti-inline-choice identifier="A">Venus</qti-inline-choice></qti-inline-choice-interaction></p>
  <qti-slider-interaction response-identifier="SLIDER" lower-bound="0" upper-bound="10" step="1" step-label="true"/>
  <qti-hottext-interaction response-identifier="HOTTEXT" max-choices="2"><p>Two <qti-hottext identifier="A">selected</qti-hottext>, <qti-hottext identifier="B">so</qti-hottext> that one is <qti-hottext identifier="C">unavailable</qti-hottext>.</p></qti-hottext-interaction>
  <qti-gap-match-interaction response-identifier="GAPS"><qti-gap-text identifier="W" match-max="1">winter</qti-gap-text><qti-gap-text identifier="S" match-max="2">summer</qti-gap-text><p>In <qti-gap identifier="G"/> or <qti-gap identifier="H"/>.</p></qti-gap-match-interaction>
  <qti-match-interaction response-identifier="MATCH" max-associations="2"><qti-simple-match-set><qti-simple-associable-choice identifier="A" match-max="1">Venus</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="B" match-max="1">Mars</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>
  <qti-associate-interaction response-identifier="PAIR" max-associations="2"><qti-simple-associable-choice identifier="A" match-max="1">Venus</qti-simple-associable-choice><qti-simple-associable-choice identifier="B" match-max="1">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="C" match-max="1">Jupiter</qti-simple-associable-choice></qti-associate-interaction>
  <qti-order-interaction response-identifier="ORDER"><qti-simple-choice identifier="A">Venus</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice></qti-order-interaction>
  <qti-upload-interaction response-identifier="UPLOAD"><qti-prompt>Give a file.</qti-prompt></qti-upload-interaction>
  <qti-graphic-order-interaction response-identifier="PLACES">${PICTURE}<qti-hotspot-choice identifier="A" shape="circle" coords="60,100,20"/></qti-graphic-order-interaction>
  <qti-graphic-associate-interaction response-identifier="LINES" max-associations="1">${PICTURE}<qti-associable-hotspot identifier="A" match-max="1" shape="circle" coords="60,100,20"/><qti-associable-hotspot identifier="B" match-max="1" shape="circle" coords="160,100,20"/></qti-graphic-associate-interaction>
  <qti-hotspot-interaction response-identifier="SPOT" max-choices="1">${PICTURE}<qti-hotspot-choice identifier="A" shape="circle" coords="60,100,20"/></qti-hotspot-interaction>
  <qti-select-point-interaction response-identifier="POINT" max-choices="1">${PICTURE}</qti-select-point-interaction>
  <qti-position-object-stage>${PICTURE}<qti-position-object-interaction response-identifier="ROVER" max-choices="1">${PICTURE}</qti-position-object-interaction></qti-position-object-stage>
  <qti-drawing-interaction response-identifier="DRAWING">${PICTURE}</qti-drawing-interaction>
  <qti-media-interaction response-identifier="MEDIA" autostart="false" max-plays="2"><audio src="/test/images/none.mp3"/></qti-media-interaction>
  <qti-end-attempt-interaction response-identifier="HINT" title="Show a hint"/>
</div>`;

const DECLARATIONS = [
  ["CHOICE", "single", "identifier"],
  ["CLEARED", "single", "identifier"],
  ["ESSAY", "single", "string"],
  ["ENTRY", "single", "string"],
  ["INLINE", "single", "identifier"],
  ["SLIDER", "single", "integer"],
  ["HOTTEXT", "multiple", "identifier"],
  ["GAPS", "multiple", "directedPair"],
  ["MATCH", "multiple", "directedPair"],
  ["PAIR", "multiple", "pair"],
  ["ORDER", "ordered", "identifier"],
  ["UPLOAD", "single", "file"],
  ["PLACES", "ordered", "identifier"],
  ["LINES", "multiple", "pair"],
  ["SPOT", "single", "identifier"],
  ["POINT", "single", "point"],
  ["ROVER", "single", "point"],
  ["DRAWING", "single", "file"],
  ["MEDIA", "single", "integer"],
  ["HINT", "single", "boolean"],
]
  .map(
    ([name, cardinality, type]) =>
      `<qti-response-declaration identifier="${name ?? ""}" cardinality="${cardinality ?? ""}" base-type="${type ?? ""}"/>`,
  )
  .join("");

const RESPONSES: Readonly<Record<string, QtiValue>> = {
  CLEARED: { base: { identifier: "A" } },
  HOTTEXT: { list: { identifier: ["A", "B"] } },
  GAPS: { list: { directedPair: [["W", "G"]] } },
  MATCH: { list: { directedPair: [["A", "B"]] } },
  PAIR: { list: { pair: [["A", "B"]] } },
  PLACES: { list: { identifier: ["A"] } },
  LINES: { list: { pair: [["A", "B"]] } },
};

/** `element` and what it is drawn within, through slots and shadow roots. */
function withAncestors(element: Element): Element[] {
  const root = element.getRootNode();
  const around =
    element.assignedSlot ??
    element.parentElement ??
    (root instanceof ShadowRoot ? root.host : undefined);
  return [element, ...(around === undefined ? [] : withAncestors(around))];
}

/** The background nearest beneath `element`, its own included. */
function backgroundOf(element: Element): string {
  const background = withAncestors(element)
    .map((at) => getComputedStyle(at).backgroundColor)
    .find((color) => color.startsWith("rgb("));
  if (background === undefined) {
    throw new Error("no background lies beneath the element");
  }
  return background;
}

/**
 * The contrast that the text of `element` needs: less where it is that of a
 * control that is unavailable (WCAG 2.2, success criterion 1.4.3).
 */
function leastContrastOf(element: Element): number {
  return withAncestors(element).some((at) =>
    at.matches(':disabled, [aria-disabled="true"]'),
  )
    ? 3
    : 4.5;
}

/** The elements shown within `root` that hold text of their own. */
function textsOf(root: ShadowRoot): Element[] {
  return allThroughShadowRoots(root, "*").filter(
    (element) =>
      !(element instanceof SVGElement) &&
      !["style", "option"].includes(element.localName) &&
      element.checkVisibility({ visibilityProperty: true }) &&
      [...element.childNodes].some(
        (node) => node instanceof Text && node.data.trim() !== "",
      ),
  );
}

/** player/accessibility#Question on a dark background */
test.each(["light", "dark", "high-contrast"])(
  "in the %s variant each text of an interaction can be read on a dark background of the content",
  async (variant) => {
    const { item } = await placeInteraction(
      itemMarkup(INTERACTIONS, DECLARATIONS),
      "provatia-choice-interaction",
      { base: location.origin, responses: RESPONSES },
    );
    item.setAttribute("data-provatia-variant", variant);
    item.brokenConstraints = { ["CHOICE" as ResponseId]: ["min_choices"] };
    const backdrop = document.createElement("style");
    backdrop.textContent = BACKDROP;
    bodyRoot(item).prepend(backdrop);
    const texts = () => textsOf(bodyRoot(item));
    await expect
      .poll(() => texts().map(({ textContent }) => textContent.trim()))
      .toEqual(
        expect.arrayContaining([
          ENGLISH.strings.item.wide,
          "Clear my answer",
          "Choose more answers.",
          "selected",
          "winter",
          "No answer",
        ]),
      );
    // Once the colours that change with the variant have changed.
    await expect
      .poll(() =>
        texts().flatMap((element) => {
          const { color } = getComputedStyle(element);
          const contrast = contrastOf(color, backgroundOf(element));
          return contrast < leastContrastOf(element)
            ? [`${contrast.toFixed(2)}: ${element.textContent.trim()}`]
            : [];
        }),
      )
      .toEqual([]);
    const joint = allThroughShadowRoots(bodyRoot(item), ".joint")[0];
    if (joint === undefined) {
      throw new Error("no line joins the sides of a pair");
    }
    expect(
      contrastOf(getComputedStyle(joint).stroke, backgroundOf(joint)),
    ).toBeGreaterThanOrEqual(3);
  },
);

/** What a keyboard reaches. */
const CONTROLS =
  'a[href], button, input, select, textarea, [contenteditable="true"], [tabindex="0"]';

/**
 * The colours of the ring that the focused `control` has, on itself or on what
 * frames it, and of the band that the ring lies on; empty where it lies on none.
 */
function ringOf(control: Element): readonly string[] {
  const drawn = [".focus-line", ".focus-halo"].flatMap((part) =>
    [...control.querySelectorAll(part)].map(
      (line) => getComputedStyle(line).stroke,
    ),
  );
  if (drawn.length > 0) {
    return drawn;
  }
  // An element of SVG reports a shadow, and shows none.
  const style = withAncestors(control)
    .filter((element) => element instanceof HTMLElement)
    .map((element) => getComputedStyle(element))
    .find(({ outlineStyle }) => outlineStyle === "solid");
  if (style === undefined) {
    return [];
  }
  const { boxShadow, outlineColor, outlineOffset, outlineWidth } = style;
  // Outwards, or inwards for a ring within its control.
  const offset = Number.parseFloat(outlineOffset);
  const [reach, band] =
    offset < 0
      ? [-offset, / 0px 0px 0px ([\d.]+)px inset$/]
      : [offset + Number.parseFloat(outlineWidth), / 0px 0px 0px ([\d.]+)px$/];
  return boxShadow
    .split(/, (?=rgb)/)
    .filter((shadow) => Number(band.exec(shadow)?.[1] ?? 0) >= reach)
    .flatMap((shadow) => [outlineColor, shadow.replace(/\).*/, ")")]);
}

/** player/accessibility#Ring of the focus on a background of the content */
test.each(["light", "dark", "high-contrast"])(
  "in the %s variant the ring around each control lies on a band that it stands out from, whatever background the content has",
  async (variant) => {
    const { item } = await placeInteraction(
      itemMarkup(INTERACTIONS, DECLARATIONS),
      "provatia-choice-interaction",
      { base: location.origin, responses: RESPONSES },
    );
    item.setAttribute("data-provatia-variant", variant);
    // The band is there at once.
    item.style.setProperty("--provatia-semantic-motion-duration-short", "0s");
    const controls = () =>
      allThroughShadowRoots(bodyRoot(item), CONTROLS).filter(
        (control) =>
          control.checkVisibility({ visibilityProperty: true }) &&
          !control.matches(":disabled"),
      ) as HTMLElement[];
    const nameOf = (control: Element) =>
      withAncestors(control)
        .map(({ localName }) => localName)
        .find((name) => name.endsWith("-interaction"));
    // Each interaction is there once it has a control.
    await expect
      .poll(() => new Set(controls().map(nameOf).filter(Boolean)).size)
      .toBe(new Set(INTERACTIONS.match(/[a-z-]+-interaction(?= )/g)).size);
    // After a key, a script gives the focus as the keyboard does.
    await userEvent.keyboard("{Tab}");
    const contrasts = controls().map((control) => {
      control.focus();
      const [ring, band] = ringOf(control);
      return {
        control: `${nameOf(control) ?? ""} ${control.outerHTML.slice(0, 90)}`,
        contrast:
          ring === undefined || band === undefined ? 0 : contrastOf(ring, band),
      };
    });
    expect(contrasts.filter(({ contrast }) => contrast < 3)).toEqual([]);
  },
);
