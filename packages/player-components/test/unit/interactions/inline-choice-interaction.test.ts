import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { accessibleNodes, labelsOf } from "../../accessibility-tree.ts";
import { placeInteraction, type Placement } from "../../placed-item.ts";

/** An inline choice of the moons of Mars, its interaction carrying `attributes`. */
function moons(attributes = ""): string {
  return itemMarkup(
    `<p>Mars has <qti-inline-choice-interaction response-identifier="RESPONSE"${attributes}><qti-inline-choice identifier="X">one moon</qti-inline-choice><qti-inline-choice identifier="Y" xml:lang="en">two  moons</qti-inline-choice></qti-inline-choice-interaction>.</p>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
  );
}

/**
 * The list of the inline choice the item renderer shows for `markup`,
 * placed as `shown` asks.
 */
async function placeList(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-inline-choice-interaction",
    shown,
  );
  const list = placed.component.shadowRoot?.querySelector("select");
  if (!list) {
    throw new Error("the inline choice shows no list");
  }
  return { ...placed, list };
}

test("the interaction's label is shown before the list and names it, and each option carries the id and language of its choice", async () => {
  const { component, list } = await placeList(
    itemMarkup(
      '<p>Mars has <qti-inline-choice-interaction response-identifier="RESPONSE"><qti-label>Number of moons</qti-label><qti-inline-choice identifier="X" id="two" lang="en">two moons</qti-inline-choice></qti-inline-choice-interaction>.</p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
    ),
  );
  expect(component.querySelector('[slot="label"]')?.textContent).toBe(
    "Number of moons",
  );
  const option = list.querySelector('[data-choice-identifier="X"]');
  expect(["id", "lang"].map((name) => option?.getAttribute(name))).toEqual([
    "two",
    "en",
  ]);
  expect(await accessibleNodes()).toContainEqual(
    expect.objectContaining({ role: "combobox", name: "Number of moons" }),
  );
});

/**
 * player/rendering#Options that are a picture and a formula
 * player/rendering#Options that differ by the alphabet of a letter
 * player/rendering#Options that are powers
 * player/rendering#Options that are roots
 * player/rendering#Option that is a sum in columns
 * player/rendering#Fences of an expression
 */
test("an option shows an image by its alternative text, and a formula and a script on one line", async () => {
  const { list } = await placeList(
    itemMarkup(
      '<p>Pour <qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="A">10<sup>2</sup></qti-inline-choice><qti-inline-choice identifier="B">10<sup>−4</sup></qti-inline-choice><qti-inline-choice identifier="C">2<sup>x</sup></qti-inline-choice><qti-inline-choice identifier="D">1<sup>st</sup></qti-inline-choice><qti-inline-choice identifier="X"><img src="cup.png" alt="a full cup"/></qti-inline-choice><qti-inline-choice identifier="Y"><math xmlns="http://www.w3.org/1998/Math/MathML"><semantics><mrow><mn>12</mn><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow><annotation encoding="application/x-tex">12\\frac{1}{2}</annotation></semantics></math> ml</qti-inline-choice><qti-inline-choice identifier="Z"><math xmlns="http://www.w3.org/1998/Math/MathML"><mfenced open="[" close=")"><mi>a</mi><mi>b</mi></mfenced></math></qti-inline-choice><qti-inline-choice identifier="S"><math xmlns="http://www.w3.org/1998/Math/MathML"><msqrt><mn>8</mn></msqrt></math></qti-inline-choice><qti-inline-choice identifier="T"><math xmlns="http://www.w3.org/1998/Math/MathML"><mroot><mn>8</mn><mn>3</mn></mroot></math></qti-inline-choice><qti-inline-choice identifier="U"><math xmlns="http://www.w3.org/1998/Math/MathML"><mroot><mn>8</mn><mn>5</mn></mroot></math></qti-inline-choice><qti-inline-choice identifier="V"><math xmlns="http://www.w3.org/1998/Math/MathML"><mstack><mn>424</mn><msrow><mo>+</mo><mn>33</mn></msrow></mstack></math></qti-inline-choice><qti-inline-choice identifier="W"><math xmlns="http://www.w3.org/1998/Math/MathML"><mi>v</mi></math></qti-inline-choice><qti-inline-choice identifier="WW"><math xmlns="http://www.w3.org/1998/Math/MathML"><mi mathvariant="bold">v</mi></math></qti-inline-choice></qti-inline-choice-interaction>.</p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
    ),
  );
  expect([...list.options].map(({ text }) => text)).toEqual([
    "Choose an answer",
    "10²",
    "10⁻⁴",
    "2^x",
    "1st",
    "a full cup",
    "12 1/2 ml",
    "[a,b)",
    "√8",
    "∛8",
    "8^(1/5)",
    "424; +33",
    "v",
    "𝐯",
  ]);
});

/** player/rendering#Options that are kanji with furigana */
test("an option gives each annotation of ruby in brackets after its base, in those of the ruby where it has any, and none where the annotation is empty", async () => {
  const { list } = await placeList(
    itemMarkup(
      '<p>これは<qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="A"><ruby>本<rt>ほん</rt></ruby>です</qti-inline-choice><qti-inline-choice identifier="B"><ruby>漢<rt>かん</rt>字<rt>じ</rt></ruby></qti-inline-choice><qti-inline-choice identifier="C"><ruby>月<rp>【</rp><rt>つき</rt><rp>】</rp></ruby></qti-inline-choice><qti-inline-choice identifier="D"><ruby><rb>Mars</rb> <rtc><rt>red</rt></rtc></ruby></qti-inline-choice><qti-inline-choice identifier="E"><ruby>月<rt> </rt></ruby></qti-inline-choice></qti-inline-choice-interaction></p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
    ),
  );
  expect([...list.options].slice(1).map(({ text }) => text)).toEqual([
    "本(ほん)です",
    "漢(かん)字(じ)",
    "月【つき】",
    "Mars (red)",
    "月",
  ]);
});

/**
 * player/rendering#Inline choice
 */
test("picking an option records it, and picking the first option, which stands for no choice, records NULL", async () => {
  const { list, reported } = await placeList(moons());
  expect([...list.options].map((option) => option.text)).toEqual([
    "Choose an answer",
    "one moon",
    "two moons",
  ]);
  expect(list.options[2]?.lang).toBe("en");
  await userEvent.selectOptions(list, "Y");
  expect(reported.get("RESPONSE")).toEqual({
    base: { identifier: "Y" },
  });
  await userEvent.selectOptions(list, "");
  expect(reported.get("RESPONSE")).toEqual({ base: null });
});

test("read-only, the list is marked aria-readonly and an option picked with the pointer, touch, or the keyboard gives way to the one recorded", async () => {
  const responses = { RESPONSE: { base: { identifier: "Y" } } };
  const { component, list, reported } = await placeList(moons(), {
    responses,
    readOnly: true,
  });
  const option = list.querySelector<HTMLOptionElement>(
    '[data-choice-identifier="X"]',
  );
  for (const modality of MODALITIES) {
    await activate(option ?? list, modality);
  }
  expect(list.value).toBe("Y");
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(list.getAttribute("aria-readonly")).toBe("true");
});

test("an option picked again, once the host has shown another response in its place, is recorded again", async () => {
  const { item, list, reported } = await placeList(moons());
  list.focus();
  await userEvent.keyboard("o");
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "X" } });
  reported.clear();
  item.responses = {
    ["RESPONSE" as ResponseId]: { base: { identifier: "Y" } },
  };
  await item.updateComplete;
  await expect.poll(() => list.value).toBe("Y");
  await userEvent.keyboard("o");
  expect(list.value).toBe("X");
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "X" } });
});

test("the first option shows the interaction's data-prompt, and the list the response recorded", async () => {
  const { item, list } = await placeList(moons(' data-prompt="Pick one"'));
  expect(list.options[0]?.text).toBe("Pick one");
  expect(labelsOf(list)).toEqual([{ text: "Answer", language: "en" }]);
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { base: { identifier: "X" } },
  };
  item.responses = recorded;
  await item.updateComplete;
  expect(list.value).toBe("X");
});

test("a minimum the kernel names marks the list invalid until a choice is picked", async () => {
  const { item, list } = await placeList(moons(' min-choices="1"'));
  item.brokenConstraints = { ["RESPONSE" as ResponseId]: ["min_choices"] };
  await item.updateComplete;
  expect(list.getAttribute("aria-invalid")).toBe("true");
  await userEvent.selectOptions(list, "two moons");
  expect(list.hasAttribute("aria-invalid")).toBe(false);
});

test("a class qti-input-width-<n> makes the list at least n characters wide", async () => {
  const { list } = await placeList(moons(' class="qti-input-width-20"'));
  const characters = document.createElement("span");
  characters.style.cssText = "display: inline-block; width: 20ch";
  list.after(characters);
  expect(list.getBoundingClientRect().width).toBeGreaterThanOrEqual(
    characters.getBoundingClientRect().width,
  );
});

test("an option holding an image shows its alternative text, and the first option is marked with the locale's language", async () => {
  const { list } = await placeList(
    itemMarkup(
      '<p>The red planet is <qti-inline-choice-interaction response-identifier="RESPONSE" aria-owns="elsewhere"><qti-inline-choice identifier="M"><img src="mars.png" alt="Mars"/></qti-inline-choice></qti-inline-choice-interaction>.</p><p id="elsewhere">Elsewhere</p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
    ),
  );
  expect(list.options[1]?.text).toBe("Mars");
  expect(list.options[0]?.lang).toBe("en");
  expect(list.hasAttribute("aria-owns")).toBe(false);
});
