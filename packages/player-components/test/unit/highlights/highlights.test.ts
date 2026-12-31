import type { Highlight, HighlightId } from "@provatia/attempt-controller";
import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import { pressEnterAt } from "@provatia/browser-testing/keys";
import type { ItemKey, ResponseId } from "@provatia/kernel-client";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup, RESPONSE_DECLARATION } from "../../../samples/items.ts";
import { NO_SUPPORTS, type ProvatiaItem } from "../../../src/index.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { bodyRoot, partOf, placeInPage, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** The paragraph the scenarios highlight in. */
const MARS = itemMarkup("<p>Mars has two moons</p>");

/** The supports with notes on, as the PNP document offers them turned on. */
const NOTES = turnedOn(["note-taking-on-screen"]);

/** The shared stimulus `passage-1`, holding "Phobos and Deimos". */
const PASSAGE = {
  identifier: "passage-1",
  markup:
    '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage-1" title="The moons" xml:lang="en"><qti-stimulus-body><p>Phobos and Deimos</p></qti-stimulus-body></qti-assessment-stimulus>',
};

/** An item that references `passage-1`, whose body holds `body`. */
function referencing(body: string): string {
  return itemMarkup(
    `<p>${body}</p>`,
    '<qti-assessment-stimulus-ref identifier="passage-1" href="passage-1.xml"/>',
  );
}

/**
 * Has `item` hold its highlights as a host does: each `HighlightTextEvent`
 * adds one, and each `ChangeHighlightEvent` writes a note or takes one off.
 */
function holdHighlights(item: ProvatiaItem): void {
  let made = 0;
  item.addEventListener("provatia-highlight-text", (event) => {
    made += 1;
    item.highlights = [
      ...item.highlights,
      {
        id: `highlight-${String(made)}` as HighlightId,
        region: event.region,
        start: event.start,
        end: event.end,
        text: event.text,
        note: "",
      },
    ];
  });
  item.addEventListener("provatia-change-highlight", ({ id, note }) => {
    item.highlights = item.highlights.flatMap((highlight) =>
      highlight.id !== id
        ? [highlight]
        : note === undefined
          ? []
          : [{ ...highlight, note }],
    );
  });
}

/** The highlight of "two moons" in the body of the item `I1`. */
const TWO_MOONS: Highlight = {
  id: "highlight-1" as HighlightId,
  region: { kind: "item", identifier: "I1" },
  start: 9,
  end: 18,
  text: "two moons",
  note: "",
};

/** The texts `root` shows highlighted. */
function highlighted(root: ShadowRoot): string[] {
  return [...root.querySelectorAll("mark")].map(
    ({ textContent }) => textContent,
  );
}

/** The item renderer of `markup` as the item `I1`, holding its highlights. */
async function placeHighlighting(
  markup = MARS,
  supports = NO_SUPPORTS,
): Promise<ProvatiaItem> {
  const item = placeItem(markup);
  item.itemKey = "I1" as ItemKey;
  item.supports = supports;
  holdHighlights(item);
  await item.updateComplete;
  return item;
}

/** The control of the highlight of `text` in `root`. */
function controlOf(root: ShadowRoot, text: string): HTMLElement {
  const control = [
    ...root.querySelectorAll<HTMLElement>('[role="button"]'),
  ].find((button) => button.getAttribute("aria-label")?.includes(text));
  if (control === undefined) {
    throw new Error(`no highlight of ${text} is shown`);
  }
  return control;
}

/** Waits until `item` has drawn its highlights. */
async function drawn(item: ProvatiaItem): Promise<void> {
  await item.updateComplete;
  await expect
    .poll(() => item.shadowRoot?.querySelector("style") !== null)
    .toBe(true);
}

/** player/shell#Highlight by the keyboard */
test("a candidate highlights words with the keyboard alone, and a screen reader reads them as highlighted", async () => {
  const item = await placeHighlighting();
  await item.highlight();
  const layout = item.shadowRoot?.querySelector(".layout");
  expect(layout?.getAttribute("role")).toBe("application");
  expect(document.activeElement).toBe(item);
  await userEvent.keyboard(
    "{ArrowRight}{ArrowRight}{Shift>}{ArrowRight}{/Shift}",
  );
  expect(
    item.shadowRoot?.querySelector('[role="status"]')?.textContent.trim(),
  ).toBe("two moons");
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual(["two moons"]);
  expect(item.highlights).toMatchObject([
    {
      region: { kind: "item", identifier: "I1" },
      start: 9,
      end: 18,
      text: "two moons",
    },
  ]);
  expect(layout?.hasAttribute("role")).toBe(false);
  expect(bodyRoot(item).activeElement).toBe(
    controlOf(bodyRoot(item), "two moons"),
  );
  const nodes = await accessibleNodes();
  expect(nodes).toContainEqual(expect.objectContaining({ role: "mark" }));
  expect(nodes).toContainEqual(
    expect.objectContaining({ role: "button", name: "Highlight “two moons”" }),
  );
});

/** player/shell#Highlight in a language that only a school knows */
test("the keyboard chooses the words of content whose language no browser knows", async () => {
  const item = await placeHighlighting(
    MARS.replace("<qti-item-body", '$& xml:lang="x-school"'),
  );
  await item.highlight();
  await userEvent.keyboard("{ArrowRight}{Enter}");
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual(["has"]);
});

test("text the candidate selected is highlighted, but for what a highlight holds already", async () => {
  const item = await placeHighlighting();
  item.highlights = [{ ...TWO_MOONS, start: 13, end: 18, text: "moons" }];
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual(["moons"]);
  const text = bodyRoot(item).querySelector("p")?.firstChild;
  const marked = bodyRoot(item).querySelector(
    'mark [role="button"]',
  )?.firstChild;
  if (!(text instanceof Text) || !(marked instanceof Text)) {
    throw new Error("the paragraph holds no text");
  }
  // From "has" to the end of "moons".
  document.getSelection()?.setBaseAndExtent(text, 5, marked, 5);
  await item.highlight();
  await expect
    .poll(() => item.highlights.map(({ text: marked }) => marked))
    .toEqual(["moons", "has two"]);
  expect(document.getSelection()?.rangeCount).toBe(0);
});

test("text selected from before the item on is highlighted from the start of the item", async () => {
  const before = document.createElement("p");
  before.textContent = "Question 1 of 3";
  placeInPage(before);
  const item = await placeHighlighting();
  const text = bodyRoot(item).querySelector("p")?.firstChild;
  if (!(before.firstChild instanceof Text) || !(text instanceof Text)) {
    throw new Error("the page holds no text");
  }
  document.getSelection()?.setBaseAndExtent(text, 8, before.firstChild, 4);
  await item.highlight();
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual(["Mars has"]);
});

/** player/shell#Option selected to be highlighted */
test("where the text selected is that of a control, the player shows that there is none to highlight", async () => {
  const item = await placeHighlighting(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is red?</qti-prompt><qti-simple-choice identifier="A">Venus</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice></qti-choice-interaction>',
      RESPONSE_DECLARATION,
    ),
  );
  const options = [
    ...bodyRoot(item).querySelectorAll("provatia-choice-interaction *"),
  ].filter(({ textContent }) => textContent.trim() === "Mars");
  const option = options.at(-1)?.firstChild;
  if (!(option instanceof Text)) {
    throw new Error("the item shows no option");
  }
  document.getSelection()?.selectAllChildren(option.parentElement as Node);
  await item.highlight();
  expect(item.highlights).toEqual([]);
  const status = item.shadowRoot?.querySelector('[role="status"]');
  expect(status?.textContent.trim()).toBe("There is no text to highlight.");
  expect(status?.part.value).toBe("highlight-told");
});

test("a highlight made while an interaction before it tells what its answer lacks is shown where it tells nothing", async () => {
  const markup = itemMarkup(
    '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1" data-min-selections-message="Choose one"><qti-simple-choice identifier="A">Venus</qti-simple-choice></qti-choice-interaction><p>Mars has two moons</p>',
    RESPONSE_DECLARATION,
  );
  const item = await placeHighlighting(markup);
  item.brokenConstraints = { ["RESPONSE" as ResponseId]: ["min_choices"] };
  await item.updateComplete;
  expect(bodyRoot(item).textContent).toContain("Choose one");
  await item.highlight();
  await userEvent.keyboard("{Shift>}{End}{/Shift}{Enter}");
  const again = placeItem(markup);
  again.itemKey = item.itemKey;
  again.highlights = item.highlights;
  await again.updateComplete;
  expect(highlighted(bodyRoot(again))).toEqual(["Mars has two moons"]);
});

test("the prompt of a choice interaction, selected by a triple click, is highlighted, and none of its choices", async () => {
  const item = await placeHighlighting(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is known as the red planet?</qti-prompt><qti-simple-choice identifier="A">Venus</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice></qti-choice-interaction>',
      RESPONSE_DECLARATION,
    ),
  );
  const prompt = bodyRoot(item).querySelector(".qti-prompt");
  if (prompt === null) {
    throw new Error("the item shows no prompt");
  }
  await userEvent.tripleClick(prompt);
  await item.highlight();
  await expect
    .poll(() => highlighted(bodyRoot(item)))
    .toEqual(["Which planet is known as the red planet?"]);
});

test("text selected in a component's shadow root, after the content a slot shows when nothing is assigned to it, is highlighted where the component shows its slots", async () => {
  const item = await placeHighlighting();
  // A component of the content, as an interaction is, which shows a slot
  // and then text of its own.
  const component = document.createElement("div");
  component.attachShadow({ mode: "open" }).innerHTML =
    "<slot><span>Fallback</span></slot><p>Of its own</p>";
  bodyRoot(item).querySelector("p")?.append(component);
  const own = component.shadowRoot?.querySelector("p")?.firstChild;
  if (!(own instanceof Text)) {
    throw new Error("the component holds no text");
  }
  const text = bodyRoot(item).querySelector("p")?.firstChild;
  if (!(text instanceof Text)) {
    throw new Error("the paragraph holds no text");
  }
  document.getSelection()?.setBaseAndExtent(text, 9, own, 2);
  await item.highlight();
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual(["two moons"]);
});

/** player/shell#Highlight in a stimulus shared by two items */
test("a highlight in a shared stimulus is shown beside the next item that references it", async () => {
  const item = placeItem(referencing("Which moon is larger?"));
  item.itemKey = "I1" as ItemKey;
  item.stimuli = [PASSAGE];
  item.highlights = [
    {
      ...TWO_MOONS,
      region: { kind: "stimulus", identifier: "passage-1" },
      start: 0,
      end: 6,
      text: "Phobos",
    },
  ];
  await drawn(item);
  const stimulusRoot = () => {
    const root =
      item.shadowRoot?.querySelector('[part="stimulus"]')?.shadowRoot;
    if (root == null) {
      throw new Error("the item shows no stimulus");
    }
    return root;
  };
  expect(highlighted(stimulusRoot())).toEqual(["Phobos"]);
  item.markup = referencing("Which moon is closer?");
  item.itemKey = "I2" as ItemKey;
  await drawn(item);
  expect(bodyRoot(item).textContent).toContain("closer");
  expect(highlighted(stimulusRoot())).toEqual(["Phobos"]);
});

/** player/shell#Highlight taken off */
test("a highlight taken off leaves the paragraph without one, and a screen reader reads none", async () => {
  const item = await placeHighlighting();
  item.highlights = [TWO_MOONS];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").focus();
  await userEvent.keyboard("{Enter}");
  const remove = item.shadowRoot?.querySelector<HTMLButtonElement>(
    '[part="highlight"] button',
  );
  expect(remove?.textContent.trim()).toBe("Take the highlight off");
  remove?.focus();
  // Another key goes before it, or it is the second of two presses.
  await userEvent.keyboard("{Shift}{Enter}");
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual([]);
  expect(item.highlights).toEqual([]);
  expect(bodyRoot(item).querySelector("p")?.textContent).toBe(
    "Mars has two moons",
  );
  expect(await accessibleNodes()).not.toContainEqual(
    expect.objectContaining({ role: "mark" }),
  );
});

/** player/accessibility#Question after a highlight taken off by the keyboard */
test("once a highlight is taken off by the keyboard, Tab enters the question", async () => {
  const item = await placeHighlighting();
  item.highlights = [
    {
      ...TWO_MOONS,
      id: "highlight-2" as HighlightId,
      start: 0,
      end: 4,
      text: "Mars",
    },
    TWO_MOONS,
  ];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").focus();
  await userEvent.keyboard("{Enter}");
  item.shadowRoot
    ?.querySelector<HTMLButtonElement>('[part="highlight"] button')
    ?.focus();
  // Another key goes before it, or it is the second of two presses.
  await userEvent.keyboard("{Shift}{Enter}");
  await expect.poll(() => highlighted(bodyRoot(item))).toEqual(["Mars"]);
  const before = document.createElement("button");
  item.before(before);
  onTestFinished(() => before.remove());
  before.focus();
  await userEvent.tab();
  expect(bodyRoot(item).activeElement).toBe(controlOf(bodyRoot(item), "Mars"));
});

/** player/shell#Highlight in forced colours */
test("in forced colours a highlight is underlined, apart from the words around it", async () => {
  await chromiumProtocol().send("Emulation.setEmulatedMedia", {
    features: [{ name: "forced-colors", value: "active" }],
  });
  try {
    const item = await placeHighlighting();
    item.highlights = [TWO_MOONS];
    await drawn(item);
    const mark = bodyRoot(item).querySelector("mark");
    const paragraph = bodyRoot(item).querySelector("p");
    if (mark === null || paragraph === null) {
      throw new Error("the item shows no highlight");
    }
    expect(matchMedia("(forced-colors: active)").matches).toBe(true);
    expect(getComputedStyle(mark).textDecorationLine).toBe("underline");
    expect(getComputedStyle(paragraph).textDecorationLine).toBe("none");
  } finally {
    await chromiumProtocol().send("Emulation.setEmulatedMedia", {
      features: [],
    });
  }
});

/** player/shell#Note written by the keyboard */
test("a note written by the keyboard on a highlight is reached from it again after a move, and read as its note", async () => {
  const item = await placeHighlighting(MARS, NOTES);
  item.highlights = [TWO_MOONS];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").focus();
  await userEvent.keyboard("{Enter}");
  const note = () =>
    item.shadowRoot?.querySelector<HTMLTextAreaElement>("#highlight-note");
  expect(item.shadowRoot?.activeElement).toBe(note());
  await userEvent.keyboard("Check the year");
  expect(item.highlights).toMatchObject([{ note: "Check the year" }]);
  await userEvent.keyboard("{Escape}");
  expect(note()).toBeNull();
  // Another item, and back.
  item.markup = itemMarkup("<p>Venus has none</p>");
  item.itemKey = "I2" as ItemKey;
  await drawn(item);
  item.markup = MARS;
  item.itemKey = "I1" as ItemKey;
  await drawn(item);
  const control = controlOf(bodyRoot(item), "two moons");
  expect(control.getAttribute("aria-label")).toBe(
    "Highlight “two moons”, with a note",
  );
  control.focus();
  await userEvent.keyboard("{Enter}");
  expect(note()?.value).toBe("Check the year");
  expect(await accessibleNodes()).toContainEqual({
    role: "textbox",
    name: "Note",
    description:
      "Notes stay on this device. They do not follow the test to another.",
  });
});

/** player/rendering#Arabic note in an English interface */
test("a note in Arabic runs from right to left", async () => {
  const item = await placeHighlighting(MARS, NOTES);
  item.highlights = [TWO_MOONS];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").focus();
  await userEvent.keyboard("{Enter}");
  const note = partOf(item, "#highlight-note", "note");
  expect(getComputedStyle(note).direction).toBe("ltr");
  await userEvent.fill(note, "هذا كتاب.");
  await expect.poll(() => getComputedStyle(note).direction).toBe("rtl");
});

/** player/shell#Note longer than allowed */
test("a note keeps 2,000 characters, and says that a note holds no more", async () => {
  const item = await placeHighlighting(MARS, NOTES);
  item.highlights = [{ ...TWO_MOONS, note: "a".repeat(1999) }];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").click();
  await item.updateComplete;
  const note =
    item.shadowRoot?.querySelector<HTMLTextAreaElement>("#highlight-note");
  note?.focus();
  note?.setSelectionRange(1999, 1999);
  await userEvent.keyboard("bc");
  expect(note?.value).toHaveLength(2000);
  expect(item.highlights[0]?.note).toHaveLength(2000);
  await expect
    .poll(() =>
      item.shadowRoot?.querySelector("#highlight-full")?.textContent.trim(),
    )
    .toBe("A note holds at most 2,000 characters.");
});

/** player/shell#Attempt without a PNP document */
test("without notes turned on, a highlight offers no note", async () => {
  const item = await placeHighlighting();
  item.highlights = [TWO_MOONS];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").click();
  await item.updateComplete;
  expect(item.shadowRoot?.querySelector('[part="highlight"]')).not.toBeNull();
  expect(item.shadowRoot?.querySelector("textarea")).toBeNull();
});

/** Whether `element` is shown to who sees, at a size that can be read. */
function isSeen(element: Element | null | undefined): boolean {
  return (element?.getBoundingClientRect().width ?? 0) > 100;
}

/** player/shell#Highlight over the bound */
test("an attempt that holds 500 highlights says and shows so until the next press, and asks for no other", async () => {
  const item = await placeHighlighting();
  item.highlights = Array.from({ length: 500 }, (_, index) => ({
    ...TWO_MOONS,
    id: `held-${String(index)}` as HighlightId,
    region: { kind: "item" as const, identifier: "I9" },
  }));
  await drawn(item);
  let asked = 0;
  item.addEventListener("provatia-highlight-text", () => {
    asked += 1;
  });
  await item.highlight();
  await userEvent.keyboard("{ArrowRight}{Enter}");
  expect(asked).toBe(0);
  const status = item.shadowRoot?.querySelector('[role="status"]');
  expect(status?.textContent.trim()).toBe(
    "No more highlights can be made: an attempt holds at most 500.",
  );
  expect(isSeen(status)).toBe(true);
  await userEvent.click(bodyRoot(item).querySelector("p") as Element);
  expect(isSeen(status)).toBe(false);
});

/** player/shell#Highlight pressed on a phone before words are selected */
test("Highlight pressed with nothing selected shows how words are chosen, and pressed again highlights those selected since", async () => {
  const item = await placeHighlighting();
  await item.highlight();
  const keys = item.shadowRoot?.querySelector("#highlight-keys");
  expect(isSeen(keys)).toBe(true);
  expect(keys?.textContent).toContain("Select the words in the text");
  const text = [...bodyRoot(item).querySelectorAll("p")].at(-1);
  if (text === undefined) {
    throw new Error("the item shows no paragraph");
  }
  // As by touch, which moves no focus out of the text.
  getSelection()?.setBaseAndExtent(text, 0, text, text.childNodes.length);
  await item.highlight();
  await expect
    .poll(() => highlighted(bodyRoot(item)))
    .toEqual(["Mars has two moons"]);
  expect(isSeen(keys)).toBe(false);
  expect(
    item.shadowRoot?.querySelector(".layout")?.getAttribute("role"),
  ).toBeNull();
});

/** player/shell#Words far down a long text chosen by the keyboard */
test("words are chosen by the keyboard from the first in sight, and by a line", async () => {
  const lines = Array.from({ length: 100 }, (_, line) => {
    const words = Array.from(
      { length: 9 },
      (_, word) => `line${String(100 + line)}word${String(word)}`,
    );
    return `<p>${words.join(" ")}</p>`;
  });
  const item = await placeHighlighting(itemMarkup(lines.join("\n")));
  // Too wide for the page, each paragraph would take several lines.
  item.style.cssText = "display: block; inline-size: max-content";
  // What a host keeps in sight above the item covers what is below it.
  const bar = document.createElement("div");
  bar.style.cssText = "position: fixed; inset: 0 0 auto; block-size: 40px";
  document.body.append(bar);
  onTestFinished(() => bar.remove());
  const root = bodyRoot(item);
  const middle = root.querySelectorAll("p")[50];
  middle?.scrollIntoView();
  scrollBy(0, -bar.offsetHeight);

  await item.highlight();
  expect(highlighted(root)).toEqual(["line150word0"]);
  await userEvent.keyboard("{ArrowRight}{ArrowDown}");
  expect(highlighted(root)).toEqual(["line151word1"]);
  await userEvent.keyboard("{ArrowUp}");
  expect(highlighted(root)).toEqual(["line150word1"]);
  await userEvent.keyboard("{Shift>}{ArrowDown}{/Shift}");
  expect(highlighted(root).join("")).toMatch(/^line150word1 .*line151word1$/);
  await userEvent.keyboard("{Shift>}{End}{/Shift}");
  const last = root.querySelectorAll("p")[99]?.getBoundingClientRect();
  expect(last?.bottom).toBeLessThanOrEqual(innerHeight);
  await userEvent.keyboard("{ArrowDown}");
  expect(highlighted(root)).toEqual(["line199word8"]);
});

test("a word ends where its paragraph, its cell, or its line does, though no white space follows", async () => {
  const item = await placeHighlighting(
    itemMarkup(
      "<h2>Moons</h2><p>M<b>ar</b>s has two<br/>Earth has one</p><table><tr><td>Io</td><td>Europa</td></tr></table>",
    ),
  );
  await item.highlight();
  const chosen: string[] = [];
  for (let press = 0; press < 9; press += 1) {
    chosen.push(highlighted(bodyRoot(item)).join(""));
    await userEvent.keyboard("{ArrowRight}");
  }
  expect(chosen).toEqual([
    ...["Moons", "Mars", "has", "two", "Earth", "has", "one"],
    ...["Io", "Europa"],
  ]);
});

test("the keyboard's choosing stops with Escape, giving the focus back, and highlights nothing", async () => {
  const item = await placeHighlighting();
  const before = document.createElement("button");
  document.body.prepend(before);
  before.focus();
  await item.highlight();
  await userEvent.keyboard("{Escape}");
  expect(document.activeElement).toBe(before);
  expect(item.highlights).toEqual([]);
  expect(highlighted(bodyRoot(item))).toEqual([]);
  before.remove();
});

test("a highlight before which a support presents a card stays shown", async () => {
  const item = await placeHighlighting(
    itemMarkup(
      '<p><span data-catalog-idref="planet">Mars</span> has two moons</p>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "planet",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>A planet.</qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete;
  expect(bodyRoot(item).textContent).toContain("A planet.");
  item.highlights = [TWO_MOONS];
  await item.updateComplete;
  expect(highlighted(bodyRoot(item))).toEqual(["two moons"]);
});

test("text that content holds and does not show, as the source of a formula and the reading of ruby for a screen reader, is no part of a highlight", async () => {
  const item = await placeHighlighting(
    itemMarkup(
      '<p>Half <math xmlns="http://www.w3.org/1998/Math/MathML"><semantics><mfrac><mn>1</mn><mn>2</mn></mfrac><annotation encoding="application/x-tex">\\frac12</annotation></semantics></math></p><p xml:lang="ja"><ruby>本<rp>(</rp><rt>ほん</rt><rp>)</rp></ruby></p>',
    ),
  );
  for (const paragraph of bodyRoot(item).querySelectorAll("p")) {
    document.getSelection()?.selectAllChildren(paragraph);
    await item.highlight();
    await item.updateComplete;
    // The control of the highlight, which the focus reaches.
    expect(bodyRoot(item).activeElement?.checkVisibility()).toBe(true);
  }
  expect(item.highlights.map(({ text }) => text)).toEqual(["Half 12", "本"]);
});

/** player/shell#Text hidden from a screen reader selected to be highlighted */
test("text that a screen reader is not given, where the control of a highlight would have no name, is no part of a highlight, and none of its words is chosen by the keyboard", async () => {
  const item = await placeHighlighting(
    itemMarkup(
      '<p>Mars <b data-qti-suppress-tts="all">has two</b> moons</p><p data-qti-suppress-tts="screen-reader">Phobos</p><p aria-hidden="true">Deimos</p>',
    ),
  );
  const root = bodyRoot(item);
  const [mars, ...hidden] = root.querySelectorAll("p");
  const status = () => item.shadowRoot?.querySelector('[role="status"]');
  for (const paragraph of hidden) {
    document.getSelection()?.selectAllChildren(paragraph);
    await item.highlight();
    await item.updateComplete;
    expect(status()?.textContent.trim()).toBe("There is no text to highlight.");
  }
  document.getSelection()?.removeAllRanges();
  await item.highlight();
  await userEvent.keyboard("{End}");
  expect(status()?.textContent.trim()).toBe("moons");
  await userEvent.keyboard("{Escape}");

  document.getSelection()?.selectAllChildren(mars as Element);
  await item.highlight();
  await item.updateComplete;
  expect(highlighted(root)).toEqual(["Mars", "moons"]);
  expect(root.querySelector('[aria-hidden="true"] [role="button"]')).toBeNull();
});

test("words are chosen by the keyboard while a highlight has the focus", async () => {
  const item = await placeHighlighting();
  item.highlights = [TWO_MOONS];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").focus();
  // As the control "Highlight" does where a press of it takes no focus.
  await item.highlight();
  await userEvent.keyboard("{ArrowRight}");
  expect(
    item.shadowRoot?.querySelector('[role="status"]')?.textContent.trim(),
  ).toBe("has");
  expect(highlighted(bodyRoot(item))).toEqual(["has", "two moons"]);
});

test("the note open on a highlight closes at a press outside it, which opens that of another highlight pressed", async () => {
  const item = await placeHighlighting(MARS, NOTES);
  item.highlights = [
    {
      ...TWO_MOONS,
      id: "first" as HighlightId,
      start: 0,
      end: 4,
      text: "Mars",
    },
    TWO_MOONS,
  ];
  await drawn(item);
  const root = bodyRoot(item);
  const panel = () => item.shadowRoot?.querySelector('[part="highlight"]');
  await userEvent.click(controlOf(root, "Mars"));
  expect(panel()?.querySelector("p")?.textContent).toContain("Mars");
  await userEvent.click(panel()?.querySelector("textarea") as Element);
  expect(panel()?.querySelector("p")?.textContent).toContain("Mars");
  await userEvent.click(controlOf(root, "two moons"));
  expect(panel()?.querySelector("p")?.textContent).toContain("two moons");
  await userEvent.click(document.body, { position: { x: 1, y: 1 } });
  expect(panel()).toBeNull();
});

test("the note open on a highlight closes as another item is shown", async () => {
  const item = await placeHighlighting(MARS, NOTES);
  item.highlights = [TWO_MOONS];
  await drawn(item);
  controlOf(bodyRoot(item), "two moons").focus();
  await userEvent.keyboard("{Enter}");
  const panel = () => item.shadowRoot?.querySelector('[part="highlight"]');
  expect(panel()).not.toBeNull();
  item.markup = itemMarkup("<p>Venus has none</p>");
  item.itemKey = "I2" as ItemKey;
  await item.updateComplete;
  expect(panel()).toBeNull();
});

test.each([1, 40])(
  "with %i highlights shown, a key of a note changes nothing in the content, and a word chosen by the keyboard its mark alone",
  async (count) => {
    const words = Array.from(
      { length: 40 },
      (_, index) => `word${String(index + 10)}`,
    );
    const item = await placeHighlighting(
      itemMarkup(`<p>${words.join(" ")}</p>`),
      NOTES,
    );
    item.highlights = words.slice(0, count).map((text, index) => ({
      ...TWO_MOONS,
      id: `highlight-${String(index)}` as HighlightId,
      start: index * 7,
      end: index * 7 + 6,
      text,
    }));
    await item.updateComplete;
    const changed: Node[] = [];
    const changes = new MutationObserver((records) => {
      changed.push(...records.map(({ target }) => target));
    });
    controlOf(bodyRoot(item), "word10").focus();
    await userEvent.keyboard("{Enter}a");
    await item.updateComplete;
    changes.observe(bodyRoot(item), {
      attributes: true,
      childList: true,
      subtree: true,
    });
    await userEvent.keyboard("b");
    await item.updateComplete;
    expect(item.highlights[0]?.note).toBe("ab");
    expect(changed).toEqual([]);
    await userEvent.keyboard("{Escape}");
    await item.highlight();
    // Each word chosen once, its text is split from the words around it.
    await userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowLeft}");
    changed.length = 0;
    await userEvent.keyboard("{ArrowRight}");
    // The mark around the one word taken off, and that around the next put on
    // with its two ends.
    expect(changed).toHaveLength(6);
  },
);

/** player/accessibility#Highlight opened by a key pressed twice */
test("Enter pressed twice on a highlight opens its panel and leaves the highlight, and pressed twice on Close leaves the panel closed", async () => {
  const item = await placeHighlighting();
  item.highlights = [TWO_MOONS];
  await drawn(item);
  const panel = () => item.shadowRoot?.querySelector('[part="highlight"]');
  const start = performance.now();
  controlOf(bodyRoot(item), "two moons").focus();
  pressEnterAt(start);
  expect(panel()?.contains(item.shadowRoot?.activeElement ?? null)).toBe(true);
  pressEnterAt(start);
  expect(item.highlights).toEqual([TWO_MOONS]);
  expect(panel()).not.toBeNull();

  await userEvent.keyboard("{Tab}");
  pressEnterAt(start);
  expect(panel()).toBeNull();
  pressEnterAt(start);
  expect(panel()).toBeNull();
});

/** player/accessibility#Note opened on a highlight just made */
test("Enter pressed twice on the control that has words chosen highlights none, and on the words chosen opens the note of their highlight", async () => {
  const item = await placeHighlighting(MARS, NOTES);
  const start = performance.now();
  await item.highlight();
  pressEnterAt(start);
  await item.updateComplete;
  expect(item.highlights).toEqual([]);
  await userEvent.keyboard("{ArrowRight}");
  pressEnterAt(start);
  await expect.poll(() => item.highlights).toHaveLength(1);
  await item.updateComplete;
  await expect
    .poll(() => bodyRoot(item).activeElement)
    .toBe(controlOf(bodyRoot(item), "has"));
  pressEnterAt(start);
  expect(item.shadowRoot?.activeElement?.localName).toBe("textarea");
});
