// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import type { HighlightId } from "@provatia/attempt-controller";
import type { ItemKey } from "@provatia/kernel-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { type ActiveSupports, type ProvatiaItem } from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { ENGLISH, ENGLISH_LATER } from "../../../src/locales/index.ts";
import { withoutFile } from "../../blocked-files.ts";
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

/** The supports that read aloud, at the defaults. */
const READS_ALOUD = spokenOn(readAloudWith());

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
 * resolves with the item renderer and what speech synthesis was given,
 * recorded in `spoken`, once the reading ends.
 */
async function readItem(
  body: string,
  supports: ActiveSupports,
  spoken = recordSpeech(),
): Promise<{ item: ProvatiaItem; spoken: Spoken[] }> {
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
    READS_ALOUD,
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

/** player/accessibility#Content hidden by its author */
test("read-aloud passes over content its author hides from assistive technology, and reads what is suppressed for screen readers alone", async () => {
  const { spoken } = await readItem(
    '<p>Mars <span aria-hidden="true">♂</span> has <span data-qti-suppress-tts="screen-reader">two</span> moons</p>',
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual(["Mars has two moons"]);
});

/** player/accessibility#Alternative text read aloud */
test("read-aloud speaks what content gives in place of a formula, a picture, and a part of a line", async () => {
  const { spoken } = await readItem(
    '<p>Find <math xmlns="http://www.w3.org/1998/Math/MathML" alttext="one half"><mfrac><mn>1</mn><mn>2</mn></mfrac></math> of angle <span aria-label="T, P, A">TPA</span> on <img src="map.png" alt="the map"/></p>',
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual([
    "Find one half of angle T, P, A on the map",
  ]);
});

test("read-aloud speaks the text of a highlight, and not the name of its control", async () => {
  const spoken = recordSpeech();
  const item = placeItem(itemMarkup("<p>Mars has two moons</p>"));
  item.itemKey = "I1" as ItemKey;
  item.supports = READS_ALOUD;
  item.highlights = [
    {
      id: "highlight-1" as HighlightId,
      region: { kind: "item", identifier: "I1" },
      start: 9,
      end: 18,
      text: "two moons",
      note: "",
    },
  ];
  await item.updateComplete;
  await expect
    .poll(() => bodyRoot(item).querySelector("mark [aria-label]"))
    .not.toBeNull();
  readAloudControl(item)?.click();
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["Mars has two moons"]);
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
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual(["Spell ABC"]);
});

test("read-aloud speaks the reading of ruby once, after its base and in its sentence", async () => {
  const { spoken } = await readItem(
    '<p xml:lang="ja">これは<ruby>本<rp>(</rp><rt>ほん</rt><rp>)</rp></ruby>です。</p>',
    READS_ALOUD,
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
  item.supports = READS_ALOUD;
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

/** player/accessibility#Recording of a spoken card that does not load */
test("read-aloud speaks what refers to a spoken card whose recording does not load, and plays the recording once it can", async () => {
  const unblock = await withoutFile("/gallery/sounds/");
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<p data-catalog-idref="prompt">Which planet is largest?</p><p>Choose one.</p>',
    ),
  );
  item.base = location.origin;
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "prompt",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="spoken"><qti-file-href mime-type="audio/wav">/gallery/sounds/tone.wav</qti-file-href></qti-card>',
    },
  ];
  item.supports = READS_ALOUD;
  await item.updateComplete;
  const recording = bodyRoot(item).querySelector("audio");
  const read = async () => {
    spoken.length = 0;
    await userEvent.click(readAloudControl(item) ?? item);
    await expect
      .poll(() => readAloudControl(item)?.textContent.trim())
      .toBe(ENGLISH.strings.readAloud.start);
    return spoken.map(({ text }) => text);
  };
  expect(await read()).toEqual(["Which planet is largest?", "Choose one."]);
  await unblock();
  expect(await read()).toEqual(["Choose one."]);
  expect(recording?.ended).toBe(true);
});

/** player/accessibility#Spoken card of text */
test("read-aloud speaks the text of a spoken card in place of what refers to it, and what refers to a file it cannot play", async () => {
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<p>Find <span data-catalog-idref="text">TPA</span></p><p data-catalog-idref="file">Choose one.</p>',
    ),
  );
  item.catalogCards = [
    ["text", "<qti-html-content>Tea Pea A</qti-html-content>"],
    [
      "file",
      '<qti-file-href mime-type="application/xml">/v1/assets/grant/root/choose.xml</qti-file-href>',
    ],
  ].map(([catalog = "", content = ""]) => ({
    document: { kind: "item" },
    catalog,
    card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="spoken">${content}</qti-card>`,
  }));
  item.supports = READS_ALOUD;
  await item.updateComplete;
  readAloudControl(item)?.click();
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["Find", "Tea Pea A", "Choose one."]);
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
  const spoken = recordSpeech();
  const languages = () => spoken.map(({ text, language }) => [text, language]);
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
  await expect.poll(() => languages().at(-1)).toEqual(["red", "en"]);
  expect(languages().slice(0, 2)).toEqual([
    ["Mars is red.", "en"],
    ["Mars berwarna merah.", "id"],
  ]);
});

/** player/accessibility#Options read aloud */
test("read-aloud speaks the options of an inline choice where it stands", async () => {
  const { spoken } = await readItem(
    '<p>Mars has <qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="A">one moon</qti-inline-choice><qti-inline-choice identifier="B">two moons</qti-inline-choice></qti-inline-choice-interaction>.</p>',
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual([
    "Mars has one moon, two moons.",
  ]);
});

/** player/accessibility#Word of another language read aloud */
test("read-aloud speaks a word of another language within a paragraph in that language, and breaks at no part that says nothing", async () => {
  const { spoken } = await readItem(
    '<p xml:lang="id">Arti kata <span xml:lang="ar" dir="rtl">كتاب</span> adalah<span xml:lang="en"> </span>buku, atau <i xml:lang="en">book</i>.</p>',
    READS_ALOUD,
  );
  expect(spoken.map(({ text, language }) => [text, language])).toEqual([
    ["Arti kata", "id"],
    ["كتاب", "ar"],
    ["adalah buku, atau", "id"],
    ["book.", "en"],
  ]);
});

/** player/accessibility#Formulas read aloud */
test("read-aloud says a formula, a superscript, and a subscript in the words of the text's language", async () => {
  const math = (content: string) =>
    `<math xmlns="http://www.w3.org/1998/Math/MathML">${content}</math>`;
  const parts = [
    "10<sup>2</sup>",
    "H<sub>2</sub>O",
    math("<mfrac><mn>1</mn><mn>2</mn></mfrac>"),
    math("<msqrt><mi>a</mi><mo>+</mo><mi>b</mi></msqrt>"),
    math('<mfenced open="[" close=")"><mn>0</mn><mn>1</mn></mfenced>'),
  ];
  const { spoken } = await readItem(
    ["en", "id"]
      .flatMap((language) =>
        parts.map((part) => `<p xml:lang="${language}">${part}</p>`),
      )
      .join(""),
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual([
    "10 to the power of 2",
    "H 2 O",
    "1 over 2",
    "the square root of open bracket a+b close bracket",
    "open square bracket 0,1 close bracket",
    "10 pangkat 2",
    "H 2 O",
    "1 per 2",
    "akar kuadrat dari buka kurung a+b tutup kurung",
    "buka kurung siku 0,1 tutup kurung",
  ]);
});

/** player/accessibility#Superscript in a language of its own read aloud */
test.each([
  [
    '10<sup xml:lang="en">2</sup> m',
    [
      ["10", "id"],
      ["to the power of 2", "en"],
      ["m", "id"],
    ],
  ],
  [
    '10<sup><span xml:lang="en">2</span></sup> m',
    [
      ["10", "id"],
      ["to the power of 2", "en"],
      ["m", "id"],
    ],
  ],
  [
    'x<sub xml:lang="en">max</sub>',
    [
      ["x", "id"],
      ["sub open bracket max close bracket", "en"],
    ],
  ],
  [
    '<span xml:lang="en">10</span><sup>2</sup>',
    [
      ["10", "en"],
      ["pangkat 2", "id"],
    ],
  ],
  ["Na<sup>+</sup>", [["Na +", "id"]]],
  [
    'x<sup>n <span xml:lang="en">max</span></sup>',
    [
      ["x pangkat n", "id"],
      ["max", "en"],
    ],
  ],
])(
  "read-aloud says '%s' of an Indonesian text as a script, in the language of the script",
  async (content, said) => {
    const { spoken } = await readItem(
      `<p xml:lang="id">${content}</p>`,
      READS_ALOUD,
    );
    expect(spoken.map(({ text, language }) => [text, language])).toEqual(said);
  },
);

/** player/accessibility#Letter of another alphabet read aloud */
test("read-aloud says a letter of another alphabet of mathematics by its alphabet, in the language of the text", async () => {
  const { spoken } = await readItem(
    ["en", "id"]
      .map((tag) => `<p xml:lang="${tag}">the speed 𝐯, of length v</p>`)
      .join(""),
    READS_ALOUD,
  );
  expect(spoken.map(({ text, language }) => [text, language])).toEqual([
    ["the speed bold v, of length v", "en"],
    ["the speed v tebal, of length v", "id"],
  ]);
});

/** player/accessibility#Options that are powers read aloud */
test("read-aloud says the options of an inline choice in words, though the list shows them in signs", async () => {
  const { spoken } = await readItem(
    '<p xml:lang="en"><qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="A">10<sup>2</sup></qti-inline-choice><qti-inline-choice identifier="B">10<sup>4</sup></qti-inline-choice></qti-inline-choice-interaction></p>',
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual([
    "10 to the power of 2, 10 to the power of 4",
  ]);
});

/** player/accessibility#Options that differ by the alphabet of a letter read aloud */
test("read-aloud tells the options of an inline choice apart by the alphabet of a letter, in the language of the text", async () => {
  const letter = (attributes: string) =>
    `<math xmlns="http://www.w3.org/1998/Math/MathML"><mi${attributes}>v</mi></math>`;
  const { spoken } = await readItem(
    ["en", "id"]
      .map(
        (tag) =>
          `<p xml:lang="${tag}"><qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="A">${letter("")}</qti-inline-choice><qti-inline-choice identifier="B">${letter(' mathvariant="bold"')}</qti-inline-choice></qti-inline-choice-interaction></p>`,
      )
      .join(""),
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual(["v, bold v", "v, v tebal"]);
});

/** player/accessibility#Superscript of another alphabet read aloud */
test.each([
  "x<sup>𝐧</sup>",
  'x<sup><math xmlns="http://www.w3.org/1998/Math/MathML"><mi mathvariant="bold">n</mi></math></sup>',
  '<math xmlns="http://www.w3.org/1998/Math/MathML"><msup><mi>x</mi><mi mathvariant="bold">n</mi></msup></math>',
])(
  "read-aloud says the script of '%s', one letter of another alphabet, without brackets",
  async (content) => {
    const { spoken } = await readItem(
      `<p xml:lang="en">${content}</p>`,
      READS_ALOUD,
    );
    expect(spoken.map(({ text }) => text)).toEqual([
      "x to the power of bold n",
    ]);
  },
);

/** player/accessibility#Choices read aloud */
test("read-aloud speaks each choice of an order, an associate, and a match interaction by itself", async () => {
  const choice = (name: string, identifier: string) =>
    `<qti-simple-associable-choice identifier="${identifier}" match-max="1">${name}</qti-simple-associable-choice>`;
  const planets = choice("Mars", "A") + choice("Venus", "B");
  for (const [interaction, texts] of [
    [
      '<qti-order-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-order-interaction>',
      ["Mars", "Venus"],
    ],
    [
      `<qti-associate-interaction response-identifier="RESPONSE">${planets}</qti-associate-interaction>`,
      ["Mars", "Venus"],
    ],
    [
      `<qti-match-interaction response-identifier="RESPONSE"><qti-simple-match-set>${planets}</qti-simple-match-set><qti-simple-match-set>${choice("Rocky", "C")}</qti-simple-match-set></qti-match-interaction>`,
      ["Mars", "Rocky", "Venus", "Rocky"],
    ],
  ] as const) {
    const { spoken } = await readItem(interaction, READS_ALOUD);
    expect(spoken.map(({ text }) => text)).toEqual(texts);
  }
});

/** player/accessibility#Option named with its letter */
test("read-aloud speaks the letter before a choice, and the place of a choice in an order, with the choice", async () => {
  for (const [kind, texts] of [
    ["choice", ["A. Mars", "B. Venus"]],
    ["order", ["A. Mars", "B. Venus"]],
  ] as const) {
    const { spoken } = await readItem(
      `<qti-${kind}-interaction class="qti-labels-upper-alpha" response-identifier="RESPONSE"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-${kind}-interaction>`,
      READS_ALOUD,
    );
    expect(spoken.map(({ text }) => text)).toEqual(texts);
  }
});

/** player/accessibility#Table of statements read aloud */
test.each([
  ["", "qti-match-tabular"],
  [" that the content hides", "qti-match-tabular qti-header-hidden"],
])(
  "read-aloud speaks the headings%s of a table of statements once, and then each statement",
  async (_, classes) => {
    const choices = (texts: Readonly<Record<string, string>>) =>
      `<qti-simple-match-set>${Object.entries(texts)
        .map(
          ([identifier, text]) =>
            `<qti-simple-associable-choice identifier="${identifier}" match-max="2">${text}</qti-simple-associable-choice>`,
        )
        .join("")}</qti-simple-match-set>`;
    const { spoken } = await readItem(
      `<qti-match-interaction class="${classes}" data-first-column-header="Claim" response-identifier="RESPONSE">${choices({ S1: "Mars has two moons", S2: "Mars has rings" })}${choices({ T: "True", F: "False" })}</qti-match-interaction>`,
      READS_ALOUD,
    );
    expect(spoken.map(({ text }) => text)).toEqual([
      "Claim",
      "True",
      "False",
      "Mars has two moons",
      "Mars has rings",
    ]);
  },
);

test("read-aloud speaks what an element holds that a stylesheet lays out as its children alone, and nothing that it or closed details hide", async () => {
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<div class="row"><p>Mars</p></div><div class="gone"><p>Venus</p></div><p class="unseen">Io</p><details><summary>Hint</summary>Look at its moons</details><details open="open"><summary>Note</summary>It is red</details>',
    ),
  );
  item.supports = READS_ALOUD;
  await item.updateComplete;
  const style = document.createElement("style");
  style.textContent =
    ".row { display: contents } .gone { display: none } .unseen { visibility: hidden }";
  bodyRoot(item).append(style);
  readAloudControl(item)?.click();
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["Mars", "Hint", "Note", "It is red"]);
});

test("read-aloud speaks the words on either side of a line break apart", async () => {
  const { spoken } = await readItem(
    "<p>Two moons<br/>orbit Mars</p>",
    READS_ALOUD,
  );
  expect(spoken.map(({ text }) => text)).toEqual(["Two moons orbit Mars"]);
});

test("read-aloud speaks the modal feedback that a read-only item shows after its body", async () => {
  const spoken = recordSpeech();
  const item = placeItem(PRAISED);
  item.readOnly = true;
  item.supports = READS_ALOUD;
  await item.updateComplete;
  await userEvent.click(readAloudControl(item) ?? item);
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["Mars", "Well done"]);
});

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
    expect(control?.textContent.trim()).toBe(ENGLISH_LATER.feedback.readAloud);
    await userEvent.click(control ?? feedback);
    await expect.poll(() => spoken.at(-1)?.text).toBe(text);
  }
});

/** player/accessibility#Reading at a pause */
test("a reading ends as the attempt is suspended, and starts again at the candidate's press alone", async () => {
  recordSpeech();
  const speaking = vi.spyOn(speechSynthesis, "speak").mockReturnValue();
  const silenced = vi.spyOn(speechSynthesis, "cancel");
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  const ended = document.createElement("provatia-test-feedback");
  ended.base = "https://kernel.example";
  ended.feedback = [FINISHED];
  placeInPage(ended);
  const { start, stop } = ENGLISH.strings.readAloud;
  for (const [shown, offered] of [
    [item, start],
    [ended, ENGLISH_LATER.feedback.readAloud],
  ] as const) {
    shown.supports = READS_ALOUD;
    await shown.updateComplete;
    const says = () => readAloudControl(shown)?.textContent.trim();
    const read = async () => {
      speaking.mockClear();
      readAloudControl(shown)?.click();
      await expect.poll(() => speaking.mock.calls.length).toBe(1);
      expect(says()).toBe(stop);
    };
    await read();
    silenced.mockClear();
    shown.suspended = true;
    await expect.poll(says).toBe(offered);
    expect(silenced).toHaveBeenCalled();
    // Who asks for it hears the question on the screen in the pause too.
    await read();
    speaking.mockClear();
    shown.suspended = false;
    await shown.updateComplete;
    expect(says()).toBe(stop);
    readAloudControl(shown)?.click();
    await expect.poll(says).toBe(offered);
    expect(speaking).not.toHaveBeenCalled();
  }
});

test("one reading ends as another starts, as its dialog closes, and as what it reads is replaced", async () => {
  // The voices of a device, which speak on until they are cancelled.
  recordSpeech();
  const speaking = vi.spyOn(speechSynthesis, "speak").mockReturnValue();
  const { start, stop } = ENGLISH.strings.readAloud;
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
  await expect.poll(() => says(ended)).toBe(ENGLISH_LATER.feedback.readAloud);

  const dialog = document.createElement("provatia-modal-feedback");
  dialog.base = "https://kernel.example";
  dialog.markup = PRAISED;
  dialog.supports = READS_ALOUD;
  placeInPage(dialog);
  await dialog.updateComplete;
  await read(dialog);
  dialog.shadowRoot?.querySelector("dialog")?.close();
  await expect.poll(() => says(dialog)).toBe(ENGLISH_LATER.feedback.readAloud);
  dialog.markup = PRAISED.replace("Well done", "Look closer");
  await dialog.updateComplete;
  await read(dialog);
  dialog.markup = PRAISED;
  await expect.poll(() => says(dialog)).toBe(ENGLISH_LATER.feedback.readAloud);
});

/** player/accessibility#No voice for the language */
test("what is in a language that the device has no voice for is not read in another, which the candidate is told beside the control", async () => {
  const spoken = recordSpeech(["en-US"]);
  const item = placeItem(
    itemMarkup(
      '<p xml:lang="id">Planet mana yang merah?</p><p xml:lang="en">Mars</p>',
    ),
  );
  item.supports = READS_ALOUD;
  await item.updateComplete;
  readAloudControl(item)?.click();
  const told = () =>
    item.shadowRoot
      ?.querySelector('[part="read-aloud"] + [role="status"]')
      ?.textContent.trim();
  await expect.poll(told).toBe(ENGLISH.strings.readAloud.noVoice("Indonesian"));
  await expect.poll(() => spoken.map(({ text }) => text)).toEqual(["Mars"]);
  // The next question may be in a language that it has a voice for.
  item.markup = itemMarkup("<p>Venus</p>");
  await expect.poll(told).toBe("");
});

/**
 * An item in Indonesian that a text is typed into, read aloud and echoed word
 * by word, once "Marsnya " is typed and the question has been read.
 */
async function readAndTyped(): Promise<ProvatiaItem> {
  const item = placeItem(
    itemMarkup(
      '<p xml:lang="id">Sebutkan planetnya: <qti-text-entry-interaction response-identifier="RESPONSE"/></p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  item.supports = spokenOn(
    "<reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>words</typing-echo>",
  );
  await item.updateComplete;
  const control = readAloudControl(item);
  const field = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  if (field == null || control == null) {
    throw new Error("the item shows no field, or no control");
  }
  await userEvent.type(field, "Marsnya ");
  await userEvent.click(control);
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.readAloud.start);
  return item;
}

/** player/accessibility#Voice of a service alone */
test("a voice that the browser has a service on the network speak is given neither the question nor what is typed, and counts for none", async () => {
  const spoken = recordSpeech(["en-US"], ["id-ID"]);
  const item = await readAndTyped();
  expect(spoken).toEqual([]);
  expect(
    item.shadowRoot
      ?.querySelector('[part="read-aloud"] + [role="status"]')
      ?.textContent.trim(),
  ).toBe(ENGLISH.strings.readAloud.noVoice("Indonesian"));
});

/** player/accessibility#Voice of a service beside one of the device */
test("the voice of the device is given the question and what is typed, where one of a service on the network stands before it", async () => {
  const spoken = recordSpeech(["en-US", "id_ID"], ["id-ID"]);
  await readAndTyped();
  expect(spoken.map(({ text }) => text)).toEqual([
    "Marsnya",
    "Sebutkan planetnya:",
  ]);
  for (const { voice } of spoken) {
    expect(voice).toEqual({ lang: "id_ID", localService: true });
  }
});

test("the browser chooses among the voices of the device, whose user may prefer one", async () => {
  const spoken = recordSpeech(["id-ID", "id-ID"], ["en-US"]);
  await readAndTyped();
  expect(spoken.map(({ voice }) => voice)).toEqual([undefined, undefined]);
});

test("a voice that lists the language by another name than the text is given, as the browser may not know it for one", async () => {
  const { spoken } = await readItem(
    '<p xml:lang="no">Hvilken planet er rød?</p>',
    READS_ALOUD,
    recordSpeech(["nb-NO"], ["en-US"]),
  );
  expect(spoken.map(({ voice }) => voice?.lang)).toEqual(["nb-NO"]);
});

/** player/accessibility#No voice for the language */
test("a synthesis that turns out to have no voice, on a device that lists none, is told of", async () => {
  recordSpeech([]);
  vi.spyOn(speechSynthesis, "speak").mockImplementation((utterance) => {
    queueMicrotask(() => {
      utterance.dispatchEvent(
        new SpeechSynthesisErrorEvent("error", {
          error: "synthesis-unavailable",
          utterance,
        }),
      );
    });
  });
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  item.supports = READS_ALOUD;
  await item.updateComplete;
  readAloudControl(item)?.click();
  await expect
    .poll(
      () =>
        item.shadowRoot
          ?.querySelector('[part="read-aloud"] + [role="status"]')
          ?.textContent.trim(),
      { timeout: 5_000 },
    )
    .toMatch(/^This device has no voice/);
});
