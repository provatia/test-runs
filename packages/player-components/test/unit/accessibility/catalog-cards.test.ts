import { nextEvent } from "@provatia/browser-testing/events";
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { CatalogCard } from "@provatia/kernel-client";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test, vi } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import {
  InvalidItemMarkupError,
  NO_SUPPORTS,
  type ProvatiaItem,
  RenderingFailedEvent,
} from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import {
  bodyRoot,
  directionOf,
  placeInPage,
  placeItem,
} from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** A card of `support` holding `content`, as the kernel writes one. */
function card(support: string, content: string): string {
  return `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="${support}">${content}</qti-card>`;
}

/** The text of each visible card the item renderer `item` shows. */
function shownCards(item: ProvatiaItem): string[] {
  return [...bodyRoot(item).querySelectorAll("[data-provatia-card]")]
    .filter((shown) => shown.checkVisibility())
    .map((shown) => shown.textContent.trim());
}

/**
 * The button of the control of the player's matching `selector` in the
 * content of the item renderer `item`.
 */
function controlOf(
  item: ProvatiaItem,
  selector: string,
): HTMLButtonElement | null | undefined {
  return bodyRoot(item)
    .querySelector(selector)
    ?.shadowRoot?.querySelector("button");
}

test("a card shows while its support is on, and hides once the support is turned off", async () => {
  const item = placeItem(
    itemMarkup('<p>Mars is <span data-catalog-idref="red">red</span>.</p>'),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "linguistic-guidance",
        "<qti-html-content>Red is the colour of blood.</qti-html-content>",
      ),
    },
  ];
  await item.updateComplete;
  expect(shownCards(item)).toEqual([]);
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete;
  expect(shownCards(item)).toEqual(["Red is the colour of blood."]);
  item.supports = NO_SUPPORTS;
  await item.updateComplete;
  expect(shownCards(item)).toEqual([]);
});

test("a long description shows on screen where hide-visually, an xs:boolean whose whitespace is collapsed, is false", async () => {
  const item = placeItem(
    itemMarkup('<p data-catalog-idref="chart">Rainfall by month</p>'),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "chart",
      card: card(
        "long-description",
        "<qti-html-content>Rain falls most in January.</qti-html-content>",
      ),
    },
  ];
  for (const [hidden, shown] of [
    ['hide-visually=" false "', ["Rain falls most in January."]],
    ['hide-visually="0"', ["Rain falls most in January."]],
    ['hide-visually="true"', []],
    ["", []],
  ] as const) {
    item.supports = turnedOn(
      ["long-description"],
      `<long-description ${hidden}/>`,
    );
    await item.updateComplete;
    expect(shownCards(item), hidden).toEqual(shown);
  }
});

test("the cards of a shared stimulus are presented at the elements of the stimulus that refer to their catalogs", async () => {
  const item = placeItem(itemMarkup("<p>Mars has two moons.</p>"));
  item.stimuli = [
    {
      identifier: "passage",
      markup:
        '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="Moons"><qti-stimulus-body><p data-catalog-idref="moons">Phobos and Deimos orbit Mars.</p></qti-stimulus-body></qti-assessment-stimulus>',
    },
  ];
  item.catalogCards = [
    {
      document: { kind: "stimulus", index: 0 },
      catalog: "moons",
      card: card(
        "simplified-language-portions",
        "<qti-html-content>Mars has two moons.</qti-html-content>",
      ),
    },
  ];
  item.supports = turnedOn(["simplified-language-portions"]);
  await item.updateComplete;
  const stimulus = item.shadowRoot?.querySelector('[part="stimulus"]');
  const presented = stimulus?.shadowRoot?.querySelector("[data-provatia-card]");
  expect(presented?.previousElementSibling?.textContent).toBe(
    "Phobos and Deimos orbit Mars.",
  );
  expect(presented?.textContent.trim()).toBe("Mars has two moons.");
});

test("the cards of a column follow its column group, and those of a text track its video, where the browser shows them", async () => {
  for (const [body, around] of [
    [
      '<table><colgroup><col data-catalog-idref="directions"/></colgroup><tbody><tr><td>Mars</td></tr></tbody></table>',
      "colgroup",
    ],
    [
      '<video><track data-catalog-idref="directions" kind="captions" src="captions.vtt" srclang="en"/></video>',
      "video",
    ],
  ] as const) {
    const item = placeItem(itemMarkup(body));
    item.catalogCards = [
      {
        document: { kind: "item" },
        catalog: "directions",
        card: card(
          "additional-directions",
          "<qti-html-content>Read it from the top.</qti-html-content>",
        ),
      },
    ];
    item.supports = turnedOn(["additional-directions"]);
    await item.updateComplete;
    const presented = bodyRoot(item).querySelector("[data-provatia-card]");
    expect(presented?.previousElementSibling?.localName).toBe(around);
    expect(shownCards(item)).toEqual(["Read it from the top."]);
  }
});

test("the cards that follow a column group or a video come in the order of the elements presenting them", async () => {
  for (const body of [
    '<table><colgroup data-catalog-idref="first"><col data-catalog-idref="second"/><col data-catalog-idref="third"/></colgroup><tbody><tr><td>Mars</td><td>Venus</td></tr></tbody></table>',
    '<video data-catalog-idref="first"><source data-catalog-idref="second" src="orbit.webm" type="video/webm"/><track data-catalog-idref="third" kind="captions" src="captions.vtt" srclang="en"/></video>',
  ]) {
    const item = placeItem(itemMarkup(body));
    item.catalogCards = ["first", "second", "third"].map(
      (catalog): CatalogCard => ({
        document: { kind: "item" },
        catalog,
        card: card(
          "additional-directions",
          `<qti-html-content>The ${catalog} direction.</qti-html-content>`,
        ),
      }),
    );
    item.supports = turnedOn(["additional-directions"]);
    await item.updateComplete;
    expect(shownCards(item)).toEqual([
      "The first direction.",
      "The second direction.",
      "The third direction.",
    ]);
  }
});

test("the cards of a hotspot and of an inline choice are presented in their interaction, each in a group named by its choice and in its language", async () => {
  const item = placeItem(
    itemMarkup(
      '<qti-hotspot-interaction response-identifier="HOTSPOT" max-choices="1"><img src="/orbits.svg" alt="Three planets" width="400" height="200"/><qti-hotspot-choice data-catalog-idref="earth" identifier="H1" shape="circle" coords="140,100,30" hotspot-label="Earth"/></qti-hotspot-interaction><p>Mars has <qti-inline-choice-interaction response-identifier="INLINE_CHOICE"><qti-inline-choice data-catalog-idref="moons" identifier="X" xml:lang="ar">قمران</qti-inline-choice></qti-inline-choice-interaction>.</p>',
      '<qti-response-declaration identifier="HOTSPOT" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="INLINE_CHOICE" cardinality="single" base-type="identifier"/>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "earth",
      card: card(
        "additional-directions",
        "<qti-html-content>Earth is the third planet.</qti-html-content>",
      ),
    },
    {
      document: { kind: "item" },
      catalog: "moons",
      card: card(
        "additional-directions",
        "<qti-html-content>Count Phobos and Deimos.</qti-html-content>",
      ),
    },
  ];
  item.supports = turnedOn(["additional-directions"]);
  await item.updateComplete;
  expect(
    [...bodyRoot(item).querySelectorAll("[data-provatia-card]")].map(
      (presented) => {
        const group = presented.parentElement;
        return [
          group?.parentElement?.localName,
          group?.slot,
          group?.role,
          group?.ariaLabel,
          presented.textContent.trim(),
          presented.firstElementChild?.matches(":lang(ar):dir(rtl)"),
        ];
      },
    ),
  ).toEqual([
    [
      "provatia-hotspot-interaction",
      "cards",
      "group",
      "Earth",
      "Earth is the third planet.",
      false,
    ],
    [
      "provatia-inline-choice-interaction",
      "cards",
      "group",
      "قمران",
      "Count Phobos and Deimos.",
      true,
    ],
  ]);
});

/** player/accessibility#Card entry in the language of the element */
test("the entry of a card of a support not in a language is the one in the language of the element that refers to its catalog", async () => {
  const item = placeItem(
    itemMarkup(
      '<p xml:lang="fr">La planète <span data-catalog-idref="red">rouge</span>.</p>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "linguistic-guidance",
        '<qti-card-entry xml:lang="en"><qti-html-content>Red, the colour of Mars.</qti-html-content></qti-card-entry><qti-card-entry xml:lang="fr"><qti-html-content>Rouge, la couleur de Mars.</qti-html-content></qti-card-entry>',
      ),
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete;
  expect(shownCards(item)).toEqual(["Rouge, la couleur de Mars."]);
});

/**
 * player/accessibility#Translation written in the other direction
 *
 * A card that declares no language runs as the element that refers to it does.
 */
test("a card runs in the direction of its own language in a question written in the other", async () => {
  for (const [language, dir, own, content, runs] of [
    ["en", "ltr", 'xml:lang="ar"', "أي كوكب أحمر؟", "rtl"],
    ["ar", "rtl", 'xml:lang="en"', "Which planet is red?", "ltr"],
    ["ar", "rtl", 'xml:lang="en_US"', "Which planet is red?", "ltr"],
    ["ar", "rtl", "", "DNA هو جزيء.", "rtl"],
    ["ar", "rtl", 'xml:lang=""', "DNA هو جزيء.", "rtl"],
  ] as const) {
    const item = placeItem(
      itemMarkup(
        `<p xml:lang="${language}" dir="${dir}" data-catalog-idref="red">Mars</p>`,
      ),
    );
    item.catalogCards = ["linguistic-guidance", "glossary-on-screen"].map(
      (support) => ({
        document: { kind: "item" },
        catalog: "red",
        card: card(
          support,
          `<qti-card-entry ${own} default="true"><qti-html-content>${content}</qti-html-content></qti-card-entry>`,
        ),
      }),
    );
    item.supports = turnedOn(["linguistic-guidance", "glossary-on-screen"]);
    await item.updateComplete;
    controlOf(item, '[data-support="glossary-on-screen"]')?.click();
    expect(
      [
        ...bodyRoot(item).querySelectorAll(
          '[role="note"] > *, [data-provatia-card="glossary-on-screen"]',
        ),
      ].map((shown) => [
        shown.textContent.trim(),
        getComputedStyle(shown).direction,
      ]),
      `${own} in ${language}`,
    ).toEqual([
      [content, runs],
      [content, runs],
    ]);
  }
});

/** player/accessibility#Card entry without a language */
test("an entry that declares no language is presented as in that of the element, and as no translation", async () => {
  const item = placeItem(
    itemMarkup('<p data-catalog-idref="red">Mars is red.</p>'),
  );
  item.catalogCards = ["linguistic-guidance", "keyword-translation"].map(
    (support) => ({
      document: { kind: "item" },
      catalog: "red",
      card: card(
        support,
        `<qti-card-entry><qti-html-content>${support}</qti-html-content></qti-card-entry>`,
      ),
    }),
  );
  item.supports = turnedOn(
    ["linguistic-guidance", "keyword-translation"],
    '<keyword-translation xml:lang="es"/>',
  );
  await item.updateComplete;
  expect(shownCards(item)).toEqual(["linguistic-guidance"]);
});

/** player/accessibility#Card entries for each reading type */
test("of a spoken card's entries, the one for the reading type of the PNP document is presented", async () => {
  for (const [setting, shown] of [
    ["<reading-type>computer-read-aloud</reading-type>", "Press play."],
    ["<reading-type>screen-reader</reading-type>", "Use its commands."],
    ["<reading-type/>", "Use its commands."],
  ] as const) {
    const item = placeItem(
      itemMarkup('<p data-catalog-idref="answer">Type your answer.</p>'),
    );
    item.catalogCards = [
      {
        document: { kind: "item" },
        catalog: "answer",
        card: card(
          "spoken",
          '<qti-card-entry data-reading-type="computer-read-aloud"><qti-html-content>Press play.</qti-html-content></qti-card-entry><qti-card-entry data-reading-type="screen-reader"><qti-html-content>Use its commands.</qti-html-content></qti-card-entry>',
        ),
      },
    ];
    item.supports = turnedOn(["spoken"], `<spoken>${setting}</spoken>`);
    await item.updateComplete;
    expect(shownCards(item), setting).toEqual([shown]);
  }
});

test("a card's file of a type the player cannot show is offered for download, named by the file", async () => {
  const item = placeItem(itemMarkup('<p data-catalog-idref="mars">Mars</p>'));
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "mars",
      card: card(
        "braille",
        '<qti-file-href mime-type="application/x-brf">/v1/assets/grant/root/mars%20map.brf</qti-file-href>',
      ),
    },
  ];
  item.supports = turnedOn(["braille"]);
  await item.updateComplete;
  const download = controlOf(item, "[data-download]");
  expect(download?.textContent).toBe("Download mars map.brf");
});

/**
 * player/accessibility#Catalog support in modal feedback
 */
test("modal feedback shown once the item turns read-only presents the cards of its catalogs", async () => {
  const item = placeItem(
    itemMarkup(
      "<p>Which planet is nearest the Sun?</p>",
      "",
      '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="nearest"><qti-content-body><p><span data-catalog-idref="orbit">Mercury</span> orbits nearest the Sun.</p></qti-content-body></qti-modal-feedback>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "orbit",
      card: card(
        "linguistic-guidance",
        "<qti-html-content>An orbit is the path around a star.</qti-html-content>",
      ),
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete;
  item.readOnly = true;
  await item.updateComplete;
  const presented = item.shadowRoot
    ?.querySelector('[part="feedback"] > div')
    ?.shadowRoot?.querySelector("[data-provatia-card]");
  expect(presented?.textContent.trim()).toBe(
    "An orbit is the path around a star.",
  );
  expect(presented?.checkVisibility()).toBe(true);
});

test("the test feedback presents the cards of its catalogs that the supports turn on", async () => {
  const feedback = document.createElement("provatia-test-feedback");
  feedback.base = "https://kernel.example";
  feedback.feedback = [
    '<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="DONE" show-hide="show" identifier="complete"><qti-content-body><p data-catalog-idref="done">Part 1 complete</p></qti-content-body></qti-test-feedback>',
  ];
  const cards: CatalogCard[] = [
    {
      document: { kind: "test_feedback", index: 0 },
      catalog: "done",
      card: card(
        "additional-directions",
        "<qti-html-content>Go on to part 2.</qti-html-content>",
      ),
    },
  ];
  feedback.catalogCards = cards;
  feedback.supports = turnedOn(["additional-directions"]);
  placeInPage(feedback);
  await feedback.updateComplete;
  const presented = findThroughShadowRoots(feedback, "[data-provatia-card]");
  expect(presented?.textContent.trim()).toBe("Go on to part 2.");
  expect(presented?.checkVisibility()).toBe(true);
});

test("the test feedback chooses a card's entry by the PNP document it is given last", async () => {
  const feedback = document.createElement("provatia-test-feedback");
  feedback.base = "https://kernel.example";
  feedback.feedback = [
    '<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="DONE" show-hide="show" identifier="complete"><qti-content-body><p data-catalog-idref="done">Part 1 complete</p></qti-content-body></qti-test-feedback>',
  ];
  feedback.catalogCards = [
    {
      document: { kind: "test_feedback", index: 0 },
      catalog: "done",
      card: card(
        "keyword-translation",
        '<qti-card-entry xml:lang="fr"><qti-html-content>Partie 1 terminée</qti-html-content></qti-card-entry><qti-card-entry xml:lang="id"><qti-html-content>Bagian 1 selesai</qti-html-content></qti-card-entry>',
      ),
    },
  ];
  const translatedInto = (language: string) =>
    turnedOn(
      ["keyword-translation"],
      `<keyword-translation xml:lang="${language}"/>`,
    );
  feedback.supports = translatedInto("fr");
  placeInPage(feedback);
  await feedback.updateComplete;
  feedback.supports = translatedInto("id");
  await feedback.updateComplete;
  const presented = findThroughShadowRoots(feedback, "[data-provatia-card]");
  expect(presented?.textContent.trim()).toBe("Bagian 1 selesai");
});

test("a glossary entry's control is named by its term, in the content's language, and a note is named in the locale's language and holds the card in the content's", async () => {
  const item = placeItem(
    itemMarkup(
      '<p>Write <span data-catalog-idref="book">كتاب (book)</span> in <span data-catalog-idref="red">red</span>.</p>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "book",
      card: card(
        "glossary-on-screen",
        "<qti-html-content>Pages bound together.</qti-html-content>",
      ),
    },
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "linguistic-guidance",
        "<qti-html-content>Red is the colour of blood.</qti-html-content>",
      ),
    },
  ];
  item.locale = INDONESIAN;
  item.supports = turnedOn(["glossary-on-screen", "linguistic-guidance"]);
  await item.updateComplete;
  const control = controlOf(item, '[data-support="glossary-on-screen"]');
  expect([control?.textContent, control?.getAttribute("lang")]).toEqual([
    "Definisi كتاب (book)",
    "id",
  ]);
  expect(control?.querySelector("bdi")?.matches(":lang(en):dir(ltr)")).toBe(
    true,
  );
  const note = bodyRoot(item).querySelector('[role="note"]');
  expect([note?.ariaLabel, note?.getAttribute("lang")]).toEqual([
    "Panduan bahasa",
    "id",
  ]);
  expect(note?.firstElementChild?.getAttribute("lang")).toBe("en");
});

/** player/rendering#Term with furigana */
test.for([
  [
    '<span data-catalog-idref="book"><ruby>本<rp>(</rp><rt>ほん</rt><rp>)</rp></ruby></span>',
    "本(ほん)",
  ],
  ['<ruby data-catalog-idref="book">本<rt>ほん</rt></ruby>', "本(ほん)"],
  ['<ruby>本<rt data-catalog-idref="book">ほん</rt></ruby>', "ほん"],
  ['<ruby>本<rtc data-catalog-idref="book"><rt>ほん</rt></rtc></ruby>', "ほん"],
] as const)(
  "a glossary entry's control names the term %s, each annotation of a ruby in it once",
  async ([term, name]) => {
    const item = placeItem(itemMarkup(`<p>これは${term}です。</p>`));
    item.catalogCards = [
      {
        document: { kind: "item" },
        catalog: "book",
        card: card(
          "glossary-on-screen",
          "<qti-html-content>Pages bound together.</qti-html-content>",
        ),
      },
    ];
    item.supports = turnedOn(["glossary-on-screen"]);
    await item.updateComplete;
    const control = controlOf(item, '[data-support="glossary-on-screen"]');
    expect(control?.querySelector("bdi")?.textContent).toBe(name);
  },
);

test("a glossary entry's control is named by its term alone where another card stands in the element", async () => {
  const item = placeItem(
    itemMarkup(
      '<table><tbody><tr><td data-catalog-idref="mars">Mars</td></tr></tbody></table>',
    ),
  );
  item.catalogCards = ["linguistic-guidance", "glossary-on-screen"].map(
    (support) => ({
      document: { kind: "item" },
      catalog: "mars",
      card: card(
        support,
        "<qti-html-content>The fourth planet.</qti-html-content>",
      ),
    }),
  );
  item.supports = turnedOn(["linguistic-guidance", "glossary-on-screen"]);
  await item.updateComplete;
  const control = controlOf(item, '[data-support="glossary-on-screen"]');
  expect(control?.querySelector("bdi")?.textContent).toBe("Mars");
});

/** player/design-system#Arabic name on a right-to-left page */
test("a card's file the kernel refuses to return is not saved, and the failure is told and reported", async () => {
  const fetching = vi
    .spyOn(window, "fetch")
    .mockResolvedValue(new Response("expired", { status: 403 }));
  const clicking = vi.spyOn(HTMLAnchorElement.prototype, "click");
  onTestFinished(() => {
    fetching.mockRestore();
    clicking.mockRestore();
  });
  const item = placeItem(itemMarkup('<p data-catalog-idref="mars">Mars</p>'));
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "mars",
      card: card(
        "braille",
        '<qti-file-href mime-type="application/x-brf">/v1/assets/grant/root/المريخ.brf</qti-file-href>',
      ),
    },
  ];
  item.supports = turnedOn(["braille"]);
  await item.updateComplete;
  const reported = nextEvent<RenderingFailedEvent>(
    item,
    RenderingFailedEvent.type,
  );
  const button = controlOf(item, "[data-download]");
  button?.click();
  expect((await reported).error).toBeInstanceOf(Error);
  expect(clicking).not.toHaveBeenCalled();
  item.dir = "rtl";
  expect(
    directionOf(
      item,
      "The file “المريخ.brf” could not be downloaded. Try again.",
    ),
  ).toBe("ltr");
});

test("a card that cannot be read is reported, and shows none of those before it", async () => {
  const item = placeItem(
    itemMarkup(
      '<p data-catalog-idref="mars">Mars</p><p data-catalog-idref="venus">Venus</p>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "mars",
      card: card(
        "linguistic-guidance",
        "<qti-html-content>The fourth planet.</qti-html-content>",
      ),
    },
    { document: { kind: "item" }, catalog: "venus", card: "<qti-card" },
  ];
  const reported = nextEvent<RenderingFailedEvent>(
    item,
    RenderingFailedEvent.type,
  );
  item.supports = turnedOn(["linguistic-guidance"]);
  expect((await reported).error).toBeInstanceOf(InvalidItemMarkupError);
  await item.updateComplete;
  expect(shownCards(item)).toEqual([]);
});

test("the card of a table's cell stands in the cell, and moves no other", async () => {
  const item = placeItem(
    itemMarkup(
      '<table><tbody><tr><td data-catalog-idref="red">Mars</td><td>687 days</td></tr></tbody></table>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "linguistic-guidance",
        "<qti-html-content>A planet</qti-html-content>",
      ),
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete;
  expect(shownCards(item)).toEqual(["A planet"]);
  const row = bodyRoot(item).querySelector("tr");
  expect([...(row?.children ?? [])].map(({ localName }) => localName)).toEqual([
    "td",
    "td",
  ]);
});

test("the control that downloads a card's file is marked with the locale's language", async () => {
  const item = placeItem(
    itemMarkup('<p data-catalog-idref="red">Mars</p>').replace(
      'title="Item"',
      'title="Item" xml:lang="en"',
    ),
  );
  item.locale = INDONESIAN;
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "braille",
        '<qti-file-href mime-type="text/x-brl">/v1/assets/grant-1/rot_1/mars.brf</qti-file-href>',
      ),
    },
  ];
  item.supports = turnedOn(["braille"]);
  await item.updateComplete;
  expect(controlOf(item, "[data-download]")?.getAttribute("lang")).toBe("id");
});
