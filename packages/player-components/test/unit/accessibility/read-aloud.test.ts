// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { type ActiveSupports, type ProvatiaItem } from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { bodyRoot, placeInPage, placeItem } from "../../placed-item.ts";
import { recordSpeech, type Spoken } from "../../recorded-speech.ts";
import { turnedOn } from "../../supports.ts";

/** The supports of a PNP document turning `spoken` on, with `settings`. */
function spokenOn(settings: string): ActiveSupports {
  return turnedOn(["spoken"], `<spoken>${settings}</spoken>`);
}

/** Settings of `spoken` that read aloud with `more` besides. */
function readAloudWith(more = ""): string {
  return `<reading-type>computer-read-aloud</reading-type>${more}<link-indication>none</link-indication><typing-echo>none</typing-echo>`;
}

/** The markup of an item whose modal feedback says "Well done". */
const PRAISED = itemMarkup(
  "<p>Mars</p>",
  "",
  '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="right"><qti-content-body><p>Well done</p></qti-content-body></qti-modal-feedback>',
);

/** Test feedback that says "You have finished". */
const FINISHED =
  '<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="DONE" show-hide="show" identifier="done"><qti-content-body><p>You have finished</p></qti-content-body></qti-test-feedback>';

/** The read-aloud control of `item`, if it shows one. */
function readAloudControl(item: Element): HTMLElement | null | undefined {
  return item.shadowRoot?.querySelector<HTMLElement>('[part="read-aloud"]');
}

/**
 * Has the item renderer showing `body` with `supports` read aloud, and
 * resolves with the item renderer and what speech synthesis was given
 * once the reading ends.
 */
async function readItem(
  body: string,
  supports: ActiveSupports,
): Promise<{ item: ProvatiaItem; spoken: Spoken[] }> {
  const spoken = recordSpeech();
  const item = placeItem(itemMarkup(body));
  item.supports = supports;
  await item.updateComplete;
  const control = readAloudControl(item);
  if (control == null) {
    throw new Error("the item renderer offers no read-aloud control");
  }
  await userEvent.click(control);
  // The reading has started once something is spoken, and has ended once
  // the control offers to read again.
  await expect.poll(() => spoken.length).toBeGreaterThan(0);
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.readAloud.start);
  return { item, spoken };
}

/** player/accessibility#Rate and volume */
test("read-aloud speaks a prompt at the PNP document's rate, relative to 180, and volume", async () => {
  const { spoken } = await readItem(
    "<p>Which planet is closest to the Sun?</p>",
    spokenOn(
      readAloudWith("<speech-rate>270</speech-rate><volume>0.8</volume>"),
    ),
  );
  expect(spoken.map(({ text, rate }) => [text, rate])).toEqual([
    ["Which planet is closest to the Sun?", 1.5],
  ]);
  // An utterance holds its volume as a float of 32 bits.
  expect(spoken[0]?.volume).toBeCloseTo(0.8);
});

/** player/accessibility#Default volume */
test("read-aloud speaks a prompt at volume 0.5 when the PNP document gives none", async () => {
  const { spoken } = await readItem(
    "<p>Which planet is closest to the Sun?</p>",
    spokenOn(readAloudWith("")),
  );
  expect(spoken.map(({ text, volume }) => [text, volume])).toEqual([
    ["Which planet is closest to the Sun?", 0.5],
  ]);
});

/** player/accessibility#Pitch */
test("read-aloud speaks a prompt at the PNP document's pitch, relative to 0.5", async () => {
  const { spoken } = await readItem(
    "<p>Which planet is closest to the Sun?</p>",
    spokenOn(readAloudWith("<pitch>0.75</pitch>")),
  );
  expect(spoken.map(({ text, pitch }) => [text, pitch])).toEqual([
    ["Which planet is closest to the Sun?", 1.5],
  ]);
});

/** player/accessibility#Spoken through the screen reader */
test("with spoken on and no reading type, the item renderer offers no read-aloud control and speaks nothing", async () => {
  const spoken = recordSpeech();
  const item = placeItem(itemMarkup("<p>Which planet is largest?</p>"));
  item.supports = spokenOn("");
  await item.updateComplete;
  expect(readAloudControl(item)).toBeNull();
  const paragraph = bodyRoot(item).querySelector("p");
  if (!paragraph) {
    throw new Error("the item renderer shows no paragraph");
  }
  await userEvent.click(paragraph);
  expect(spoken).toEqual([]);
});

/** player/accessibility#Read-aloud suppression */
test("read-aloud passes over content whose speech is suppressed for computer read-aloud, which stays visible", async () => {
  const { item, spoken } = await readItem(
    '<p>A figure of <span data-qti-suppress-tts="computer-read-aloud">twelve</span> boxes.</p><p data-qti-suppress-tts="all">Point A</p>',
    spokenOn(readAloudWith()),
  );
  expect(spoken.map(({ text }) => text)).toEqual(["A figure of boxes."]);
  const marked = [
    ...bodyRoot(item).querySelectorAll("[data-qti-suppress-tts]"),
  ];
  expect(marked.map((element) => element.checkVisibility())).toEqual([
    true,
    true,
  ]);
});

/** player/accessibility#Mathematics skipped */
test("read-aloud under skip-math-equations passes over MathML", async () => {
  const { spoken } = await readItem(
    '<p>Simplify <math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math></p>',
    spokenOn(
      readAloudWith("<restriction-type>skip-math-equations</restriction-type>"),
    ),
  );
  expect(spoken.map(({ text }) => text)).toEqual(["Simplify"]);
});

/** player/accessibility#SSML in a prompt */
test("read-aloud speaks the text of SSML without its markup", async () => {
  const { spoken } = await readItem(
    '<p>Spell <ssml:say-as xmlns:ssml="http://www.w3.org/2001/10/synthesis" interpret-as="characters">ABC</ssml:say-as></p>',
    spokenOn(readAloudWith()),
  );
  expect(spoken.map(({ text }) => text)).toEqual(["Spell ABC"]);
});

test("read-aloud speaks the reading of ruby once, after its base and in its sentence", async () => {
  const { spoken } = await readItem(
    '<p xml:lang="ja">これは<ruby>本<rp>(</rp><rt>ほん</rt><rp>)</rp></ruby>です。</p>',
    spokenOn(readAloudWith()),
  );
  expect(spoken.map(({ text }) => text)).toEqual(["これは本(ほん)です。"]);
});

/** player/accessibility#Spoken card played as authored */
test("read-aloud plays the recording of a spoken card in place of speaking what refers to it", async () => {
  const played: string[] = [];
  const playing = vi
    .spyOn(HTMLMediaElement.prototype, "play")
    .mockImplementation(function (this: HTMLMediaElement) {
      played.push(this.querySelector("source")?.getAttribute("src") ?? "");
      queueMicrotask(() => {
        this.dispatchEvent(new Event("ended"));
      });
      return Promise.resolve();
    });
  onTestFinished(() => playing.mockRestore());
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<p data-catalog-idref="prompt">Which planet is largest?</p><p>Choose one.</p>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "prompt",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="spoken"><qti-file-href mime-type="audio/wav">/v1/assets/grant/root/prompt.wav</qti-file-href></qti-card>',
    },
  ];
  item.supports = spokenOn(readAloudWith());
  await item.updateComplete;
  const control = readAloudControl(item);
  if (control == null) {
    throw new Error("the item renderer offers no read-aloud control");
  }
  await userEvent.click(control);
  await expect.poll(() => spoken.length).toBeGreaterThan(0);
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.readAloud.start);
  expect(played).toEqual([
    "https://kernel.example/v1/assets/grant/root/prompt.wav",
  ]);
  expect(spoken.map(({ text }) => text)).toEqual(["Choose one."]);
});

/** player/accessibility#Words echoed */
test("typing into a text entry with the typing echo words speaks each word once it is complete", async () => {
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<p>Name it: <qti-text-entry-interaction response-identifier="RESPONSE"/></p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  item.supports = spokenOn(
    "<reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>words</typing-echo>",
  );
  await item.updateComplete;
  const field = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  if (field == null) {
    throw new Error("the text entry shows no field");
  }
  await userEvent.type(field, "red planet ");
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["red", "planet"]);
});

/** player/accessibility#Words with apostrophes echoed */
test("typing into a text entry with the typing echo words speaks a word whose parts an apostrophe joins as one word", async () => {
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<p>Name it: <qti-text-entry-interaction response-identifier="RESPONSE"/></p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  item.supports = spokenOn(
    "<reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>words</typing-echo>",
  );
  await item.updateComplete;
  const field = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  if (field == null) {
    throw new Error("the text entry shows no field");
  }
  await userEvent.type(field, "don't planets' ");
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["don't", "planets"]);
});

test("read-aloud speaks each block in its language, and the typing echo in the field's", async () => {
  const languages: (readonly [string, string])[] = [];
  const speaking = vi
    .spyOn(speechSynthesis, "speak")
    .mockImplementation((utterance) => {
      languages.push([utterance.text, utterance.lang]);
      queueMicrotask(() => {
        utterance.dispatchEvent(new Event("end"));
      });
    });
  onTestFinished(() => speaking.mockRestore());
  const item = placeItem(
    itemMarkup(
      '<p>Mars is red.</p><p xml:lang="id">Mars berwarna merah.</p><p>Name it: <qti-text-entry-interaction response-identifier="RESPONSE"/></p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  item.supports = spokenOn(
    "<reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>words</typing-echo>",
  );
  await item.updateComplete;
  const control = readAloudControl(item);
  if (control == null) {
    throw new Error("the item renderer offers no read-aloud control");
  }
  await userEvent.click(control);
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.readAloud.start);
  const field = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  if (!field) {
    throw new Error("the item shows no text entry field");
  }
  await userEvent.type(field, "red ");
  await expect.poll(() => languages.at(-1)).toEqual(["red", "en"]);
  expect(languages.slice(0, 2)).toEqual([
    ["Mars is red.", "en"],
    ["Mars berwarna merah.", "id"],
  ]);
});

/** player/accessibility#Options read aloud */
test("read-aloud speaks the options of an inline choice where it stands", async () => {
  const { spoken } = await readItem(
    '<p>Mars has <qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="A">one moon</qti-inline-choice><qti-inline-choice identifier="B">two moons</qti-inline-choice></qti-inline-choice-interaction>.</p>',
    spokenOn(readAloudWith()),
  );
  expect(spoken.map(({ text }) => text)).toEqual([
    "Mars has one moon, two moons.",
  ]);
});

test("read-aloud speaks the modal feedback that a read-only item shows after its body", async () => {
  const spoken = recordSpeech();
  const item = placeItem(PRAISED);
  item.readOnly = true;
  item.supports = spokenOn(readAloudWith());
  await item.updateComplete;
  await userEvent.click(readAloudControl(item) ?? item);
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["Mars", "Well done"]);
});

/** The supports that read aloud, at the defaults. */
const READS_ALOUD = spokenOn(readAloudWith());

/** player/accessibility#Feedback read aloud */
test("modal feedback in its dialog and test feedback each offer a control that reads them aloud, and none without the support", async () => {
  const spoken = recordSpeech();
  const dialog = document.createElement("provatia-modal-feedback");
  dialog.markup = PRAISED;
  const ended = document.createElement("provatia-test-feedback");
  ended.feedback = [FINISHED];
  for (const [feedback, text] of [
    [ended, "You have finished"],
    [dialog, "Well done"],
  ] as const) {
    feedback.base = "https://kernel.example";
    placeInPage(feedback);
    await feedback.updateComplete;
    expect(readAloudControl(feedback)).toBeNull();
    feedback.supports = READS_ALOUD;
    await feedback.updateComplete;
    const control = readAloudControl(feedback);
    expect(control?.textContent.trim()).toBe(
      ENGLISH.strings.readAloud.startFeedback,
    );
    await userEvent.click(control ?? feedback);
    await expect.poll(() => spoken.at(-1)?.text).toBe(text);
  }
});

test("one reading ends as another starts, as its dialog closes, and as what it reads is replaced", async () => {
  // Speech synthesis that speaks on until it is cancelled.
  const speaking = vi.spyOn(speechSynthesis, "speak").mockReturnValue();
  onTestFinished(() => speaking.mockRestore());
  const { start, startFeedback, stop } = ENGLISH.strings.readAloud;
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  const ended = document.createElement("provatia-test-feedback");
  ended.base = "https://kernel.example";
  ended.feedback = [FINISHED];
  placeInPage(ended);
  for (const shown of [item, ended]) {
    shown.supports = READS_ALOUD;
    await shown.updateComplete;
  }
  const says = (shown: Element) => readAloudControl(shown)?.textContent.trim();
  /** Starts the reading of `shown`, and waits until something is spoken. */
  const read = async (shown: Element) => {
    speaking.mockClear();
    readAloudControl(shown)?.click();
    await expect.poll(() => speaking.mock.calls.length).toBe(1);
    expect(says(shown)).toBe(stop);
  };
  await read(item);
  item.markup = itemMarkup("<p>Venus</p>");
  await expect.poll(() => says(item)).toBe(start);
  await read(item);
  await read(ended);
  expect(says(item)).toBe(start);
  ended.feedback = [FINISHED.replace("finished", "passed")];
  await expect.poll(() => says(ended)).toBe(startFeedback);

  const dialog = document.createElement("provatia-modal-feedback");
  dialog.base = "https://kernel.example";
  dialog.markup = PRAISED;
  dialog.supports = READS_ALOUD;
  placeInPage(dialog);
  await dialog.updateComplete;
  await read(dialog);
  dialog.shadowRoot?.querySelector("dialog")?.close();
  await expect.poll(() => says(dialog)).toBe(startFeedback);
  dialog.markup = PRAISED.replace("Well done", "Look closer");
  await dialog.updateComplete;
  await read(dialog);
  dialog.markup = PRAISED;
  await expect.poll(() => says(dialog)).toBe(startFeedback);
});
