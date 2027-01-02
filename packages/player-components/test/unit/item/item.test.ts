import type { HighlightId } from "@provatia/attempt-controller";
import { nextEvent } from "@provatia/browser-testing/events";
import {
  allThroughShadowRoots,
  findThroughShadowRoots,
} from "@provatia/browser-testing/shadow-roots";
import type { ItemKey, QtiValue } from "@provatia/kernel-client";
import { LitElement } from "lit";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import {
  CHOICE_INTERACTION,
  itemMarkup,
  RESPONSE_DECLARATION,
} from "../../../samples/items.ts";
import {
  defaultRegistry,
  interactionRenderer,
  InvalidItemMarkupError,
  Registry,
  type Rendering,
  RenderingFailedEvent,
  ResponseChangedEvent,
} from "../../../src/index.ts";
import { ENGLISH, INDONESIAN } from "../../../src/locales/index.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { withoutFile } from "../../blocked-files.ts";
import {
  bodyRoot,
  directionOf,
  partOf,
  placeInPage,
  placeItem,
  renderBody,
  shown,
} from "../../placed-item.ts";
import { silence } from "../../silence.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

test("the item body takes the language, direction, and classes it declares, and otherwise the item's language", async () => {
  const markup = (body: string) =>
    `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="item" title="Mars" xml:lang="en" adaptive="false" time-dependent="false">${body}</qti-assessment-item>`;
  const { body: declared } = await renderBody(
    markup(
      '<qti-item-body xml:lang="ar" dir="rtl" class="qti-bordered"><p>المريخ</p></qti-item-body>',
    ),
  );
  expect(declared.getAttribute("lang")).toBe("ar");
  expect(declared.getAttribute("dir")).toBe("rtl");
  expect(declared.className).toBe("qti-item-body qti-bordered");
  const { item, body: inherited } = await renderBody(
    markup("<qti-item-body><p>Mars</p></qti-item-body>"),
  );
  expect(inherited.hasAttribute("lang")).toBe(false);
  expect(
    item.shadowRoot?.querySelector('[part="body"]')?.getAttribute("lang"),
  ).toBe("en");
  expect(inherited.hasAttribute("dir")).toBe(false);
});

test("the item body has the id and lang it declares", async () => {
  const { body } = await renderBody(
    itemMarkup("<p>Mars</p>").replace(
      "<qti-item-body>",
      '<qti-item-body id="mars-body" lang="id">',
    ),
  );
  expect(body.id).toBe("mars-body");
  expect(body.getAttribute("lang")).toBe("id");
});

test("the item body keeps its ARIA attributes and the support attributes it declares", async () => {
  const { body } = await renderBody(
    itemMarkup("<p>Mars</p>").replace(
      "<qti-item-body>",
      '<qti-item-body aria-describedby="mars-note" data-catalog-idref="mars" data-qti-suppress-tts="computer-read-aloud">',
    ),
  );
  expect([
    body.getAttribute("aria-describedby"),
    body.getAttribute("data-catalog-idref"),
    body.getAttribute("data-qti-suppress-tts"),
  ]).toEqual(["mars-note", "mars", "computer-read-aloud"]);
});

test("content of QTI elements keeps their id, xml:lang or else lang, direction, and ARIA attributes", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<qti-feedback-block id="hint" outcome-identifier="FEEDBACK" identifier="hint" show-hide="show" lang="ms" dir="rtl" role="note" aria-label="Hint"><qti-content-body><p>Mars</p></qti-content-body></qti-feedback-block><qti-template-inline id="unit" template-identifier="UNIT" identifier="km" show-hide="show" xml:lang="id" lang="ms">km</qti-template-inline>',
    ),
  );
  expect(shown(body)).toBe(
    [
      '<div class="qti-feedback-block" id="hint" lang="ms" dir="rtl" role="note" aria-label="Hint"><p>Mars</p></div>',
      '<span class="qti-template-inline" id="unit" lang="id" dir="ltr">km</span>',
    ].join(""),
  );
});

/**
 * player/rendering#Arabic question that begins with a Latin word
 * player/rendering#Indonesian question that begins with an Arabic word
 * player/rendering#Language that only a school knows
 */
test("a body that states no direction runs in that of its language, on a page that runs in either", async () => {
  for (const [language, stated, text, direction] of [
    ["ar", "", "DNA هو الحمض النووي.", "rtl"],
    ["ar", 'dir="auto"', "DNA هو الحمض النووي.", "rtl"],
    ["ar", 'dir="ltr"', "المريخ هو الكوكب الرابع.", "ltr"],
    ["id", "", "كتاب artinya buku.", "ltr"],
    ["id", 'xml:lang="ar" dir="auto"', "DNA هو الحمض النووي.", "rtl"],
    ["x-school", "", "Which planet is red?", "ltr"],
    // An empty language is none: the page's direction, or that of the text.
    ["", "", "المريخ هو الكوكب الرابع.", undefined],
    ["", 'dir="auto"', "المريخ هو الكوكب الرابع.", "rtl"],
  ] as const) {
    const { item } = await renderBody(
      itemMarkup(`<p>${text}</p>`)
        .replace("<qti-assessment-item", `$& xml:lang="${language}"`)
        .replace("<qti-item-body", `$& ${stated}`),
    );
    for (const page of ["ltr", "rtl"]) {
      item.dir = page;
      expect(
        directionOf(item, text),
        `${language} ${stated} on a page that is ${page}`,
      ).toBe(direction ?? page);
    }
  }
});

/** player/rendering#Arabic words in an Indonesian sentence */
test("words that state another language alone keep their place in the sentence around them", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p xml:lang="id">Kata <span xml:lang="ar">كتاب</span>, <span xml:lang="ar">قلم</span></p>',
    ),
  );
  const [first, second] = [...body.querySelectorAll("span")].map((word) =>
    word.getBoundingClientRect(),
  );
  expect(first?.right).toBeLessThan(second?.left ?? 0);
});

/** player/rendering#Arabic items of an Indonesian list */
test("the numbers of list items that run the other way than their list stay within its width", async () => {
  const { item, body } = await renderBody(
    itemMarkup(
      '<ol><li xml:lang="ar">المريخ!</li></ol><ol dir="rtl"><li xml:lang="id">Mars!</li></ol>',
    ),
  );
  for (const page of ["ltr", "rtl"]) {
    item.dir = page;
    const { scrollWidth, clientWidth } = body.closest("div") as Element;
    expect(scrollWidth, page).toBe(clientWidth);
  }
});

test("an interaction and its prompt are shown in the language and direction they declare", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE" xml:lang="id" dir="ltr"><qti-prompt xml:lang="en" aria-label="Pick a planet">Which planet?</qti-prompt><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>',
      RESPONSE_DECLARATION,
    ),
  );
  const component = body.querySelector("provatia-choice-interaction");
  expect(component?.getAttribute("lang")).toBe("id");
  expect(component?.getAttribute("dir")).toBe("ltr");
  const prompt = component?.querySelector('[slot="prompt"]');
  if (!prompt) {
    throw new Error("the choice interaction shows no prompt");
  }
  expect(shown(prompt)).toBe(
    '<div class="qti-prompt" lang="en" dir="ltr" aria-label="Pick a planet">Which planet?</div>',
  );
});

test("SSML markup shows the text it holds and nothing of its own", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p xmlns:ssml="http://www.w3.org/2001/10/synthesis">Water is <ssml:sub alias="H two O">H<sub>2</sub>O</ssml:sub><ssml:break time="1s"/>.</p>',
    ),
  );
  expect(shown(body)).toBe("<p>Water is H<sub>2</sub>O.</p>");
});

/**
 * player/rendering#Furigana read after the kanji
 */
test("the reading of ruby follows its base as text that is not seen, and the annotation is hidden from assistive technology", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p xml:lang="ja">これは <ruby>本<rt>ほん</rt></ruby>です。<ruby>漢<rp>(</rp><rt>かん</rt><rp>)</rp>字<rt>じ</rt></ruby></p>',
    ),
  );
  expect(shown(body)).toBe(
    '<p lang="ja" dir="ltr">これは <span><ruby>本<rt aria-hidden="true">ほん</rt></ruby><span class="qti-visually-hidden">(ほん)</span></span>です。<span><ruby>漢<rp>(</rp><rt aria-hidden="true">かん</rt><rp>)</rp>字<rt aria-hidden="true">じ</rt></ruby><span class="qti-visually-hidden">(かんじ)</span></span></p>',
  );
});

/**
 * player/rendering#QTI content inside SSML or MathML
 */
test("inside SSML or MathML, only inline HTML that names no file is shown of the QTI content", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p xmlns:ssml="http://www.w3.org/2001/10/synthesis" xmlns:m="http://www.w3.org/1998/Math/MathML"><ssml:emphasis>The moon <b>Phobos</b></ssml:emphasis><ssml:sub alias="Phobos"><img src="/phobos.png" alt="Phobos"/></ssml:sub><ssml:sub alias="Phobos"><span><qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">A</qti-simple-choice></qti-choice-interaction></span></ssml:sub><m:math><m:semantics><m:mi>x</m:mi><m:annotation-xml encoding="application/xhtml+xml"><div>x</div></m:annotation-xml></m:semantics></m:math></p>',
    ),
  );
  expect(shown(body)).toBe(
    '<p>The moon <b>Phobos</b><provatia-wide-content inline=""><math><semantics><mi>x</mi><annotation-xml encoding="application/xhtml+xml"></annotation-xml></semantics></math></provatia-wide-content></p>',
  );
});

/** player/rendering#Picture whose fallback text has furigana */
test("the fallback text of an object gives each annotation of ruby in brackets, in those of the ruby where it has any", async () => {
  const text =
    "<ruby>本<rt>ほん</rt></ruby>と<ruby>月<rp>【</rp><rt>つき</rt><rp>】</rp></ruby>";
  const { body } = await renderBody(
    itemMarkup(
      `<p><object data="/v1/assets/grant/root/images/orbit.png" type="image/png">${text}</object><object data="/v1/assets/grant/root/audio/orbit.mp3" type="audio/mpeg">${text}</object></p>`,
    ),
  );
  expect([
    body.querySelector("img")?.alt,
    body.querySelector("audio")?.ariaLabel,
  ]).toEqual(["本(ほん)と月【つき】", "本(ほん)と月【つき】"]);
});

/**
 * player/rendering#Object showing an image
 * player/rendering#Object with audio
 */
test("an object of an image, audio, or video type is shown as an image, audio, or video element", async () => {
  const { body } = await renderBody(
    itemMarkup(
      [
        '<object data="/v1/assets/grant/root/images/orbit.png" type="image/png" width="320">An orbit</object>',
        '<object data="/v1/assets/grant/root/audio/orbit.mp3" type="audio/mpeg" width="320">The orbit, narrated</object>',
        '<object data="/v1/assets/grant/root/video/orbit.mp4" type="video/mp4" height="180">The orbit, filmed</object>',
      ]
        .map((object) => `<p>${object}</p>`)
        .join(""),
    ),
  );
  expect(shown(body)).toBe(
    [
      '<p><img alt="An orbit" width="320" src="https://kernel.example/v1/assets/grant/root/images/orbit.png"></p>',
      '<p><audio aria-label="The orbit, narrated" crossorigin="anonymous" controls="" src="https://kernel.example/v1/assets/grant/root/audio/orbit.mp3"></audio><provatia-volume-control></provatia-volume-control></p>',
      '<p><video aria-label="The orbit, filmed" height="180" crossorigin="anonymous" controls="" src="https://kernel.example/v1/assets/grant/root/video/orbit.mp4"></video><provatia-volume-control></provatia-volume-control></p>',
    ].join(""),
  );
});

/**
 * player/rendering#Object embedding a web page
 * player/rendering#Object with an SVG image
 */
test("an object of any other type, SVG, or no type, or without an http or https URL, shows its fallback content", async () => {
  const { body } = await renderBody(
    itemMarkup(
      [
        '<object data="https://example.org/" type="text/html"><param name="mode" value="full"/>A web page</object>',
        '<object data="/v1/assets/grant/root/images/planets.svg" type="image/svg+xml">A diagram</object>',
        '<object data="https://example.org/page">An untyped resource</object>',
        '<object data="javascript:alert(1)" type="image/png">A script</object>',
      ]
        .map((object) => `<p>${object}</p>`)
        .join(""),
    ),
  );
  expect(shown(body)).toBe(
    "<p>A web page</p><p>A diagram</p><p>An untyped resource</p><p>A script</p>",
  );
});

test("an interaction without a component shows its prompt only", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<qti-custom-interaction response-identifier="RESPONSE"><qti-prompt>Order them</qti-prompt></qti-custom-interaction>',
    ),
  );
  expect(shown(body)).toBe('<div class="qti-prompt">Order them</div>');
});

test("a renderer registered for an element replaces the built-in one", async () => {
  const registry = new Registry(defaultRegistry);
  registry.define("qti-prompt", (element, context) => {
    const heading = document.createElement("h2");
    heading.append(context.renderChildren(element));
    return heading;
  });
  const { body } = await renderBody(
    itemMarkup(
      '<qti-custom-interaction response-identifier="RESPONSE"><qti-prompt>Pick one</qti-prompt></qti-custom-interaction>',
    ),
    registry,
  );
  expect(shown(body)).toBe("<h2>Pick one</h2>");
});

test("a renderer registered for the prompt renders the prompt of a built-in interaction", async () => {
  const registry = new Registry(defaultRegistry);
  registry.define("qti-prompt", (element, context) => {
    const heading = document.createElement("h2");
    heading.append(context.renderChildren(element));
    return heading;
  });
  const { body } = await renderBody(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE"><qti-prompt>Pick one</qti-prompt><qti-simple-choice identifier="A">A</qti-simple-choice></qti-choice-interaction>',
      RESPONSE_DECLARATION,
    ),
    registry,
  );
  const prompt = body.querySelector(
    'provatia-choice-interaction > [slot="prompt"]',
  );
  if (!prompt) {
    throw new Error("the choice interaction shows no prompt");
  }
  expect(shown(prompt)).toBe("<h2>Pick one</h2>");
});

test("a component whose module fails to load is reported, and the item's update fails with its error", async () => {
  const failure = new Error("the module of the component cannot be fetched");
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("provatia-unloadable-interaction", () =>
      Promise.reject(failure),
    ),
  );
  // The update, and so the report, follows in a microtask.
  const item = placeItem(
    itemMarkup(CHOICE_INTERACTION, RESPONSE_DECLARATION),
    registry,
  );
  const reported = nextEvent<RenderingFailedEvent>(
    item,
    RenderingFailedEvent.type,
  );
  await expect(item.updateComplete).rejects.toBe(failure);
  expect((await reported).error).toBe(failure);
});

for (const [title, markup] of [
  ["markup that is not well-formed XML", itemMarkup("<p>unclosed")],
  [
    "a response declaration whose base type QTI 3 does not define",
    itemMarkup(
      "<p>text</p>",
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="intOrIdentifier"/>',
    ),
  ],
] as const) {
  test(`${title} is reported, and the item's update fails with its error`, async () => {
    // The update, and so the report, follows in a microtask.
    const item = placeItem(markup);
    const reported = nextEvent<RenderingFailedEvent>(
      item,
      RenderingFailedEvent.type,
    );
    const error: unknown = await item.updateComplete.catch(
      (error: unknown) => error,
    );
    expect(error).toBeInstanceOf(InvalidItemMarkupError);
    expect((await reported).error).toBe(error);
    expect(
      item.shadowRoot?.querySelector('[part="body"]')?.shadowRoot,
    ).toBeNull();
  });
}

test("a module that fails to load after the markup was replaced is not reported", async () => {
  let fail: (error: Error) => void = () => undefined;
  const loading = new Promise<never>((_, reject) => {
    fail = reject;
  });
  const renderings: Rendering[] = [];
  let firstRendered: () => void = () => undefined;
  const rendered = new Promise<void>((resolve) => {
    firstRendered = resolve;
  });
  class RecordingRegistry extends Registry {
    override render(...parameters: Parameters<Registry["render"]>) {
      const rendering = super.render(...parameters);
      renderings.push(rendering);
      firstRendered();
      return rendering;
    }
  }
  const registry = new RecordingRegistry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("provatia-unloadable-interaction", () => loading),
  );
  const reported: RenderingFailedEvent[] = [];
  const item = placeItem(
    itemMarkup(CHOICE_INTERACTION, RESPONSE_DECLARATION),
    registry,
  );
  item.addEventListener(RenderingFailedEvent.type, (event) => {
    reported.push(event);
  });
  await rendered;
  item.markup = itemMarkup("<p>Another item</p>");
  await item.updateComplete;
  fail(new Error("the module of the component cannot be fetched"));
  // Handlers of one promise run in the order they were attached: the item
  // renderer's ran before this one.
  await renderings[0]?.loaded.catch(() => undefined);
  expect(reported).toEqual([]);
});

/** player/rendering#Question left before its code has loaded */
test("a question whose portable custom interaction has not loaded is as good as valid, and gives way to the next", async () => {
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-portable-custom-interaction",
    interactionRenderer("provatia-unloadable-interaction", () =>
      Promise.reject(new TypeError("Failed to fetch")),
    ),
  );
  const item = placeItem(
    itemMarkup(
      '<qti-portable-custom-interaction response-identifier="RESPONSE" module="count" custom-interaction-type-identifier="urn:count"><qti-interaction-markup/></qti-portable-custom-interaction>',
      RESPONSE_DECLARATION,
    ),
    registry,
  );
  await nextEvent(item, RenderingFailedEvent.type);
  expect(await item.reportValidity()).toBe(true);
  expect(() => {
    item.disconnectedCallback();
  }).not.toThrow();
  item.markup = itemMarkup("<p>Why is Mars red?</p>");
  await item.updateComplete;
  expect(bodyRoot(item).textContent).toContain("Why is Mars red?");
});

test("an item takes a change that comes just as the code of a host's component has loaded", async () => {
  const { promise: loaded, resolve: load } = Promise.withResolvers<undefined>();
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("school-late-choice", () => loaded),
  );
  const item = placeItem(
    itemMarkup(CHOICE_INTERACTION, RESPONSE_DECLARATION),
    registry,
  );
  await expect
    .poll(() => bodyRoot(item).querySelector("school-late-choice"))
    .not.toBeNull();
  item.locale = INDONESIAN;
  item.readOnly = true;
  // Lit takes the properties away from the element until it first renders.
  customElements.define(
    "school-late-choice",
    class extends LitElement {
      static override properties = { interaction: { attribute: false } };
    },
  );
  load(undefined);
  await item.updateComplete;
});

/**
 * player/rendering#Video with captions
 * player/rendering#Recording that names no way to start it
 */
test("audio and video offer the browser's controls of playback, also where content names no way to start them, are followed by the control of their volume, and request their media and caption tracks in CORS mode", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p><audio src="/v1/assets/grant/root/audio/orbit.mp3" controls="controls"/></p><video src="/v1/assets/grant/root/video/orbit.mp4" crossorigin="use-credentials"><track kind="captions" src="/v1/assets/grant/root/video/orbit.vtt" srclang="en"/></video>',
    ),
  );
  expect(shown(body)).toBe(
    [
      '<p><audio src="https://kernel.example/v1/assets/grant/root/audio/orbit.mp3" controls="" crossorigin="anonymous"></audio><provatia-volume-control></provatia-volume-control></p>',
      '<video src="https://kernel.example/v1/assets/grant/root/video/orbit.mp4" crossorigin="anonymous" controls="">',
      '<track kind="captions" src="https://kernel.example/v1/assets/grant/root/video/orbit.vtt" srclang="en"></video><provatia-volume-control></provatia-volume-control>',
    ].join(""),
  );
});

/** player/rendering#Recording that names no way to start it */
test("the browser's controls of a recording are as high in a question as in any page", async () => {
  const { body } = await renderBody(
    itemMarkup('<p>Listen.</p><audio src="/orbit.mp3"/>'),
  );
  const plain = document.createElement("audio");
  plain.controls = true;
  placeInPage(plain);
  const heights = [body.querySelector("audio"), plain].map(
    (audio) => audio?.getBoundingClientRect().height,
  );
  expect(heights[1]).toBeGreaterThan(20);
  expect(heights[0]).toBe(heights[1]);
});

test("a boolean attribute that is true is carried over empty, and one that is false is not carried over", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<video controls="controls" loop="true" muted="false"><track kind="captions" src="/v1/assets/grant/root/video/orbit.vtt" srclang="en" default="false"/></video><details open="1"><summary>Phases</summary></details><details open="0"><summary>Tides</summary></details>',
    ),
  );
  expect(shown(body)).toBe(
    [
      '<video controls="" loop="" crossorigin="anonymous">',
      '<track kind="captions" src="https://kernel.example/v1/assets/grant/root/video/orbit.vtt" srclang="en"></video><provatia-volume-control></provatia-volume-control>',
      '<details open=""><summary>Phases</summary></details>',
      "<details><summary>Tides</summary></details>",
    ].join(""),
  );
});

test("audio or video that content mutes starts muted", async () => {
  const { body } = await renderBody(
    itemMarkup('<audio muted="true"/><video muted="false"/>'),
  );
  expect(
    [...body.querySelectorAll("audio, video")].map(
      (media) => (media as HTMLMediaElement).muted,
    ),
  ).toEqual([true, false]);
});

test("a stylesheet the item declares is loaded inside the item renderer", async () => {
  const { item } = await renderBody(
    itemMarkup(
      "<p>text</p>",
      '<qti-stylesheet href="/v1/assets/grant/root/style.css" type="text/css"/>',
    ),
  );
  expect(bodyRoot(item).querySelector("link")?.getAttribute("href")).toBe(
    "https://kernel.example/v1/assets/grant/root/style.css",
  );
  expect(document.querySelector('link[rel="stylesheet"]')).toBeNull();
  // The body's shadow root holds it, apart from the renderer's own root.
  expect(item.shadowRoot?.querySelector("link")).toBeNull();
});

test("a stylesheet applies to the media it declares, and its title and type are not carried over", async () => {
  const { item } = await renderBody(
    itemMarkup(
      "<p>text</p>",
      '<qti-stylesheet href="/v1/assets/grant/root/print.css" type="text/css" media="print" title="Printed"/>',
    ),
  );
  const link = bodyRoot(item).querySelector("link");
  expect(link?.getAttribute("media")).toBe("print");
  expect(link?.hasAttribute("title")).toBe(false);
  expect(link?.hasAttribute("type")).toBe(false);
});

/** The markup of a shared stimulus whose body holds `body`. */
function stimulusMarkup(body: string, head = ""): string {
  return `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage-1" title="The orbit of Mars" xml:lang="en">${head}<qti-stimulus-body>${body}</qti-stimulus-body></qti-assessment-stimulus>`;
}

test("a shared stimulus is shown before the item, in a region named in the locale's words, in its language, with its stylesheets in a shadow root of its own", async () => {
  const item = placeItem(
    itemMarkup(
      "<p>How long is a year on Mars?</p>",
      '<qti-stylesheet href="/v1/assets/grant/root/item.css" type="text/css"/>',
    ),
  );
  item.stimuli = [
    {
      identifier: "passage-1",
      markup: stimulusMarkup(
        "<p>Mars takes 687 Earth days to orbit the Sun.</p>",
        '<qti-stylesheet href="/v1/assets/grant/root/passage.css" type="text/css"/>',
      ),
    },
  ];
  await item.updateComplete;
  expect(
    (await accessibleNodes())
      .filter(({ role }) => role === "region")
      .map(({ name }) => name),
  ).toEqual(["Passage"]);
  const stimulus = item.shadowRoot?.querySelector('[part="stimulus"]');
  expect(stimulus?.getAttribute("lang")).toBe("en");
  expect(
    [...(stimulus?.shadowRoot?.querySelectorAll("link") ?? [])].map((link) =>
      link.getAttribute("href"),
    ),
  ).toEqual(["https://kernel.example/v1/assets/grant/root/passage.css"]);
  expect(stimulus?.shadowRoot?.textContent.trim()).toBe(
    "Mars takes 687 Earth days to orbit the Sun.",
  );
  expect(
    [...bodyRoot(item).querySelectorAll("link")].map((link) =>
      link.getAttribute("href"),
    ),
  ).toEqual(["https://kernel.example/v1/assets/grant/root/item.css"]);
  const body = item.shadowRoot?.querySelector('[part="body"]');
  expect(
    body !== null &&
      body !== undefined &&
      stimulus?.compareDocumentPosition(body) ===
        Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBe(true);
});

/** player/rendering#Recording that plays on */
/** player/rendering#Stimulus left */
test("a stimulus the next items reference stays and its recording plays on, also after another stimulus, and leaves, its recording stopped, at an item that does not", async () => {
  const listening = (grant: string) => ({
    identifier: "listening-1",
    markup: stimulusMarkup(
      `<p>Listen.</p><audio src="/v1/assets/${grant}/root/listening.wav"/>`,
    ),
  });
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.itemKey = "ITEM-1" as ItemKey;
  item.stimuli = [listening("grant-1")];
  await item.updateComplete;
  const region = item.shadowRoot?.querySelector('[part="stimulus"]');
  const audio = region?.shadowRoot?.querySelector("audio");
  if (!region || !audio) {
    throw new Error("the stimulus shows no audio");
  }
  // The file is not served; a second of silence stands in, played over
  // and over after a gesture of the candidate, as the browser asks.
  audio.src = silence(1);
  audio.loop = true;
  await userEvent.click(region);
  await audio.play();
  const breaks: string[] = [];
  for (const type of ["pause", "emptied", "abort"]) {
    audio.addEventListener(type, () => breaks.push(type));
  }
  const regions = () => [
    ...(item.shadowRoot?.querySelectorAll('[part="stimulus"]') ?? []),
  ];
  item.itemKey = "ITEM-2" as ItemKey;
  item.markup = itemMarkup("<p>Question 2</p>");
  item.stimuli = [
    { identifier: "map", markup: stimulusMarkup("<p>Map</p>") },
    listening("grant-2"),
  ];
  await item.updateComplete;
  expect(regions()).toHaveLength(2);
  expect(regions()[1]).toBe(region);
  item.itemKey = "ITEM-3" as ItemKey;
  item.markup = itemMarkup("<p>Question 3</p>");
  item.stimuli = [listening("grant-3")];
  await item.updateComplete;
  expect(bodyRoot(item).textContent.trim()).toBe("Question 3");
  expect(regions()).toEqual([region]);
  // A pause on leaving the document would follow at a stable state.
  await new Promise(requestAnimationFrame);
  expect(audio.paused).toBe(false);
  expect(breaks).toEqual([]);
  item.itemKey = "ITEM-4" as ItemKey;
  item.markup = itemMarkup("<p>Question 4</p>");
  item.stimuli = [];
  await item.updateComplete;
  expect(item.shadowRoot?.querySelector('[part="stimulus"]')).toBeNull();
  await expect.poll(() => audio.paused).toBe(true);
});

/** player/rendering#Return to a recording that plays once */
test("a recording that plays once goes on from where it stopped as the candidate returns to it, and plays no more once it has ended", async () => {
  const recording = (name: string, grant: string) => ({
    identifier: name,
    markup: stimulusMarkup(
      `<img src="/v1/assets/${grant}/root/${name}.png" alt="A map"/><audio autoplay="true"><source src="/v1/assets/${grant}/root/${name}.wav"/></audio>`,
    ),
  });
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  await item.updateComplete;
  // Pressed in, the page may start media by itself.
  await userEvent.click(item);
  const show = async (stimulus: ReturnType<typeof recording>) => {
    item.markup = itemMarkup(`<p>On ${stimulus.identifier}</p>`);
    item.stimuli = [stimulus];
    await item.updateComplete;
    const audio = item.shadowRoot
      ?.querySelector('[part="stimulus"]')
      ?.shadowRoot?.querySelector("audio");
    if (!audio) {
      throw new Error("the stimulus shows no audio");
    }
    return audio;
  };
  const talk = await show(recording("talk", "grant-1"));
  // The file is not served; silence stands in.
  talk.src = silence(1);
  await expect.poll(() => talk.currentTime).toBeGreaterThan(0.2);
  const paused = nextEvent(talk, "pause");
  await show(recording("lecture", "grant-1"));
  await paused;
  const reached = talk.currentTime;
  const emptied = vi.fn();
  talk.addEventListener("emptied", emptied);

  expect(await show(recording("talk", "grant-2"))).toBe(talk);
  const control = talk.parentElement?.querySelector("provatia-media-start");
  expect(control?.shadowRoot?.querySelector("button")).toBeNull();
  expect(talk.currentTime).toBeCloseTo(reached, 2);
  await expect.poll(() => talk.ended).toBe(true);
  await show(recording("lecture", "grant-3"));
  expect(await show(recording("talk", "grant-3"))).toBe(talk);
  await expect
    .poll(() => talk.parentElement?.querySelector("img")?.src)
    .toBe("https://kernel.example/v1/assets/grant-3/root/talk.png");
  // Loaded by the address it was given as it went on, and not once it ended.
  expect(emptied).toHaveBeenCalledOnce();
  expect(talk.ended).toBe(true);

  // Another attempt, before which the item renderer has no item.
  item.markup = undefined;
  await item.updateComplete;
  expect(await show(recording("talk", "grant-3"))).not.toBe(talk);
});

/** player/rendering#Directions that are heard */
test("a rubric block that the next item shows too stays, and its recording plays on", async () => {
  const directions =
    '<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body><audio src="/directions.wav" autoplay="true"/></qti-content-body></qti-rubric-block>';
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.rubricBlocks = [directions];
  await item.updateComplete;
  const recording = () =>
    item.shadowRoot
      ?.querySelector('[part="rubric-blocks"] > div')
      ?.shadowRoot?.querySelector("audio");
  const audio = recording();
  if (!audio) {
    throw new Error("the rubric block shows no audio");
  }

  item.markup = itemMarkup("<p>Question 2</p>");
  item.rubricBlocks = [directions];
  await item.updateComplete;

  expect(recording()).toBe(audio);
});

test("the cards of a stimulus that stands after another in the next item are its own", async () => {
  const moon = {
    identifier: "moon",
    markup: stimulusMarkup('<p data-catalog-idref="C1">Moon</p>'),
  };
  const map = {
    identifier: "map",
    markup: stimulusMarkup('<p data-catalog-idref="C1">Map</p>'),
  };
  const guidance = (index: number, text: string) => ({
    document: { kind: "stimulus" as const, index },
    catalog: "C1",
    card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>${text}</qti-html-content></qti-card>`,
  });
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  // Another PNP document would have every stimulus rendered anew.
  const supports = turnedOn(["linguistic-guidance"]);
  item.supports = { ...supports, names: new Set() };
  item.stimuli = [moon];
  item.catalogCards = [guidance(0, "A satellite")];
  await item.updateComplete;
  item.markup = itemMarkup("<p>Question 2</p>");
  item.stimuli = [map, moon];
  item.catalogCards = [guidance(0, "A drawing"), guidance(1, "A satellite")];
  await item.updateComplete;
  item.supports = supports;
  await item.updateComplete;
  expect(
    [...(item.shadowRoot?.querySelectorAll('[part="stimulus"]') ?? [])].map(
      ({ shadowRoot }) =>
        shadowRoot?.querySelector("[data-provatia-card]")?.textContent.trim(),
    ),
  ).toEqual(["A drawing", "A satellite"]);
});

test("the cards of a stimulus that the host gives after it are shown with it", async () => {
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.supports = turnedOn(["linguistic-guidance"]);
  item.stimuli = [
    {
      identifier: "moon",
      markup: stimulusMarkup('<p data-catalog-idref="C1">Moon</p>'),
    },
  ];
  await item.updateComplete;
  item.catalogCards = [
    {
      document: { kind: "stimulus", index: 0 },
      catalog: "C1",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>A satellite</qti-html-content></qti-card>',
    },
  ];
  await item.updateComplete;
  expect(
    item.shadowRoot
      ?.querySelector('[part="stimulus"]')
      ?.shadowRoot?.querySelector("[data-provatia-card]")
      ?.textContent.trim(),
  ).toBe("A satellite");
});

test("a stimulus is shown anew where another item references another stimulus at its place, or in another language", async () => {
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.itemKey = "ITEM-1" as ItemKey;
  item.stimuli = [{ identifier: "s", markup: stimulusMarkup("<p>One</p>") }];
  await item.updateComplete;
  const first = item.shadowRoot?.querySelector('[part="stimulus"]');
  item.itemKey = "ITEM-2" as ItemKey;
  item.stimuli = [{ identifier: "s", markup: stimulusMarkup("<p>Two</p>") }];
  await item.updateComplete;
  const second = item.shadowRoot?.querySelector('[part="stimulus"]');
  expect(second).not.toBe(first);
  expect(second?.shadowRoot?.textContent.trim()).toBe("Two");
  item.itemKey = "ITEM-3" as ItemKey;
  item.locale = { ...ENGLISH };
  await item.updateComplete;
  expect(item.shadowRoot?.querySelector('[part="stimulus"]')).not.toBe(second);
});

test("the rubric blocks the kernel returns are shown above the item, in their order", async () => {
  const item = placeItem(itemMarkup("<p>Which planet is red?</p>"));
  item.rubricBlocks = [
    '<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body><p>Answer every question.</p></qti-content-body></qti-rubric-block>',
    '<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body><p>Use a pencil</p></qti-content-body></qti-rubric-block>',
    '<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body><p>Answer every question.</p></qti-content-body></qti-rubric-block>',
  ];
  await item.updateComplete;
  const blocks = item.shadowRoot?.querySelector('[part="rubric-blocks"]');
  expect(
    [...(blocks?.children ?? [])].map((block) =>
      block.shadowRoot?.textContent.trim(),
    ),
  ).toEqual([
    "Answer every question.",
    "Use a pencil",
    "Answer every question.",
  ]);
  const layout = item.shadowRoot?.querySelector(".layout");
  expect(
    layout !== null &&
      layout !== undefined &&
      blocks?.compareDocumentPosition(layout) ===
        Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBe(true);
});

test("a stimulus whose markup cannot be shown is reported, and the item's update fails with its error", async () => {
  // The update, and so the report, follows in a microtask.
  const item = placeItem(itemMarkup("<p>text</p>"));
  item.stimuli = [{ identifier: "passage-1", markup: "<p>unclosed" }];
  const reported = nextEvent<RenderingFailedEvent>(
    item,
    RenderingFailedEvent.type,
  );
  const error: unknown = await item.updateComplete.catch(
    (error: unknown) => error,
  );
  expect(error).toBeInstanceOf(InvalidItemMarkupError);
  expect((await reported).error).toBe(error);
});

/**
 * The dialog of the modal feedback `item` shows, once its
 * `<provatia-modal-feedback>` has rendered.
 */
async function modalFeedbackDialog(
  item: HTMLElement,
): Promise<HTMLDialogElement | null | undefined> {
  const feedback = item.shadowRoot?.querySelector("provatia-modal-feedback");
  await feedback?.updateComplete;
  return feedback?.shadowRoot?.querySelector<HTMLDialogElement>(
    '[part="feedback"]',
  );
}

/** The markup of an item with modal feedback, whose body holds `body`. */
function withModalFeedback(body: string): string {
  return itemMarkup(
    body,
    RESPONSE_DECLARATION,
    '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="units" title="Units"><qti-content-body><p>Review the units of your answer</p></qti-content-body></qti-modal-feedback>',
  );
}

/**
 * player/rendering#Modal feedback
 */
test("modal feedback is shown in a modal dialog, labelled as feedback, which the candidate closes to continue", async () => {
  const item = placeItem(
    withModalFeedback(
      `<p id="feedback-label">Units matter</p>${CHOICE_INTERACTION}`,
    ),
  );
  await item.updateComplete;
  const dialog = await modalFeedbackDialog(item);
  expect(dialog?.matches(":modal")).toBe(true);
  const sections = dialog?.querySelector(".sections > *")?.shadowRoot;
  expect(sections?.querySelector("h2")?.textContent).toBe("Units");
  expect(sections?.querySelector("p")?.textContent).toBe(
    "Review the units of your answer",
  );
  expect(
    dialog?.ariaLabelledByElements?.map((label) => label.textContent.trim()),
  ).toEqual(["Feedback"]);
  dialog?.querySelector<HTMLButtonElement>('[part="feedback-close"]')?.click();
  expect(dialog?.open).toBe(false);
  const responses: Record<string, QtiValue> = {
    RESPONSE: { base: { identifier: "A" } },
  };
  item.responses = responses;
  await item.updateComplete;
  expect((await modalFeedbackDialog(item))?.open).toBe(false);
});

test("an item renderer whose host shows the modal feedback shows none itself", async () => {
  const item = placeItem(withModalFeedback(CHOICE_INTERACTION));
  item.showsModalFeedback = false;
  await item.updateComplete;
  expect(item.shadowRoot?.querySelector("provatia-modal-feedback")).toBeNull();
  expect(item.shadowRoot?.querySelector('[part="feedback"]')).toBeNull();
});

test("modal feedback shown in a dialog is rendered once, by the dialog", async () => {
  const registry = new Registry(defaultRegistry);
  let rendered = 0;
  registry.define("qti-content-body", (element, context) => {
    rendered += 1;
    const content = document.createElement("div");
    content.append(context.renderChildren(element));
    return content;
  });
  const item = placeItem(withModalFeedback(CHOICE_INTERACTION), registry);
  await item.updateComplete;
  expect((await modalFeedbackDialog(item))?.open).toBe(true);
  expect(rendered).toBe(1);
});

/**
 * player/rendering#Content stylesheet and the player's controls
 */
test("an important rule of the item's stylesheet hides none of the player's controls, those in the item's content included", async () => {
  const item = placeItem(
    withModalFeedback(
      `<p><span data-catalog-idref="red">Mars</span> is red.</p>${CHOICE_INTERACTION}`,
    ).replace(
      "<qti-item-body>",
      '<qti-stylesheet href="/test/hidden-buttons.css" type="text/css"/><qti-item-body>',
    ),
  );
  // The test's server serves the stylesheet.
  item.base = location.origin;
  const card = (support: string, content: string) =>
    `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="${support}">${content}</qti-card>`;
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "glossary-on-screen",
        "<qti-html-content>The colour of rust.</qti-html-content>",
      ),
    },
    {
      document: { kind: "item" },
      catalog: "red",
      card: card(
        "braille",
        '<qti-file-href mime-type="application/x-brf">/v1/assets/grant/root/mars.brf</qti-file-href>',
      ),
    },
  ];
  item.supports = turnedOn(
    ["spoken", "glossary-on-screen", "braille"],
    "<spoken><reading-type>computer-read-aloud</reading-type></spoken>",
  );
  await item.updateComplete;
  expect(
    bodyRoot(item).querySelector("link")?.sheet?.cssRules[0]?.cssText,
  ).toBe("button { display: none !important; }");
  expect(
    item.shadowRoot?.querySelector('[part="read-aloud"]')?.checkVisibility(),
  ).toBe(true);
  expect(
    (await modalFeedbackDialog(item))
      ?.querySelector('[part="feedback-close"]')
      ?.checkVisibility(),
  ).toBe(true);
  expect(
    allThroughShadowRoots(bodyRoot(item), "button")
      .filter(({ textContent }) => /Definition|Download/.test(textContent))
      .map((control) => [control.textContent, control.checkVisibility()]),
  ).toEqual([
    ["Definition of Mars", true],
    ["Download mars.brf", true],
  ]);
});

/** player/rendering#Content fixed to the screen */
test("content laid over the whole question covers none of the item renderer's controls", async () => {
  const item = placeItem(itemMarkup("<p>Mars has two moons</p>"));
  item.itemKey = "I1" as ItemKey;
  item.supports = turnedOn(
    ["spoken"],
    "<spoken><reading-type>computer-read-aloud</reading-type></spoken>",
  );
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
  bodyRoot(item).querySelector<HTMLElement>('mark [role="button"]')?.click();
  const style = document.createElement("style");
  style.textContent = "p { position: fixed; inset: 0; z-index: 9999; }";
  bodyRoot(item).append(style);
  for (const part of ["read-aloud", "highlight"]) {
    const control = partOf(item, `[part="${part}"]`, part);
    const { left, top, width, height } = control.getBoundingClientRect();
    const topmost = item.shadowRoot?.elementFromPoint(
      left + width / 2,
      top + height / 2,
    );
    expect(topmost?.closest("[part]"), part).toBe(control);
  }
});

/** player/rendering#Question whose time counts */
test("an item whose time counts for its score says so above the question for as long as it can be answered", async () => {
  const timed = itemMarkup("<p>Which is nearest?</p>").replace(
    'time-dependent="false"',
    'time-dependent="1"',
  );
  const item = placeItem(timed);
  await item.updateComplete;
  const said = async () =>
    (await accessibleNodes())
      .filter(({ role }) => role === "StaticText")
      .map(({ name }) => name);
  expect(await said()).toEqual([
    "The time you spend on this question counts towards its score.",
    "Which is nearest?",
  ]);
  for (const [closed, open] of [
    [{ status: "closed" }, { status: "interacting" }],
    [{ readOnly: true }, { readOnly: false }],
  ] as const) {
    Object.assign(item, closed);
    await item.updateComplete;
    expect(await said()).toEqual(["Which is nearest?"]);
    Object.assign(item, open);
  }
  item.locale = INDONESIAN;
  await item.updateComplete;
  expect(await said()).toEqual([
    "Waktu yang Anda pakai untuk soal ini ikut menentukan skornya.",
    "Which is nearest?",
  ]);
  item.markup = itemMarkup("<p>Which is nearest?</p>");
  await item.updateComplete;
  expect(await said()).toEqual(["Which is nearest?"]);
});

test("a read-only item takes no response, keeps its controls focusable, and shows its modal feedback after its body, in its language", async () => {
  const item = placeItem(
    itemMarkup(
      CHOICE_INTERACTION,
      RESPONSE_DECLARATION,
      '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="units"><qti-content-body><p>Review the units of your answer</p></qti-content-body></qti-modal-feedback>',
    ).replace("<qti-assessment-item", '$& xml:lang="ar"'),
  );
  item.readOnly = true;
  const reported: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    reported.push(event.value);
  });
  await item.updateComplete;
  const component = bodyRoot(item).querySelector("provatia-choice-interaction");
  const choice = component?.shadowRoot?.querySelector("input");
  choice?.click();
  choice?.focus();
  await userEvent.keyboard(" ");
  expect(choice?.checked).toBe(false);
  expect(reported).toEqual([]);
  expect(component?.shadowRoot?.activeElement).toBe(choice);
  expect(component?.readOnly).toBe(true);
  const feedback = item.shadowRoot?.querySelector('[part="feedback"]');
  expect(feedback?.localName).toBe("div");
  const shown = feedback?.firstElementChild;
  expect(shown?.matches(":lang(ar):dir(rtl)")).toBe(true);
  expect(shown?.shadowRoot?.textContent).toContain(
    "Review the units of your answer",
  );
});

/** player/rendering#Return to a closed question */
test("a closed item shows the answers it holds, and takes no other", async () => {
  const item = placeItem(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">A</qti-simple-choice><qti-simple-choice identifier="B">B</qti-simple-choice></qti-choice-interaction><p>The <qti-text-entry-interaction response-identifier="WORD"/> planet</p>',
      `${RESPONSE_DECLARATION}<qti-response-declaration identifier="WORD" cardinality="single" base-type="string"/>`,
    ),
  );
  item.status = "closed";
  item.responses = { RESPONSE: { base: { identifier: "A" } } } as never;
  const reported: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    reported.push(event.value);
  });
  await item.updateComplete;
  const [chosen, other] = allThroughShadowRoots(
    bodyRoot(item),
    'input[type="radio"]',
  ) as HTMLInputElement[];
  other?.click();
  expect([chosen?.checked, other?.checked]).toEqual([true, false]);
  const field = findThroughShadowRoots(item, 'input:not([type="radio"])');
  expect((field as HTMLInputElement).readOnly).toBe(true);
  expect(reported).toEqual([]);
});

test("feedback blocks and inline feedback are shown where the item places them", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p>A car travels 100 km in 2 hours.</p><qti-feedback-block outcome-identifier="FEEDBACK" show-hide="show" identifier="formula"><qti-content-body><p>Speed is distance divided by time</p></qti-content-body></qti-feedback-block><p>Its speed is 50 km/h <qti-feedback-inline outcome-identifier="FEEDBACK" show-hide="show" identifier="right">Correct</qti-feedback-inline></p>',
    ),
  );
  expect(shown(body)).toBe(
    [
      "<p>A car travels 100 km in 2 hours.</p>",
      '<div class="qti-feedback-block"><p>Speed is distance divided by time</p></div>',
      '<p>Its speed is 50 km/h <span class="qti-feedback-inline">Correct</span></p>',
    ].join(""),
  );
});

test("new lists of the same stimuli and rubric blocks leave the rendering shown", async () => {
  const item = placeItem(itemMarkup("<p>Phobos</p>"));
  item.stimuli = [];
  item.rubricBlocks = [];
  await item.updateComplete;
  const paragraph = bodyRoot(item).querySelector("p");
  expect(paragraph?.textContent).toBe("Phobos");
  item.stimuli = [];
  item.rubricBlocks = [];
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("p")).toBe(paragraph);
});

test("an item of another key is rendered again, though its markup is the same", async () => {
  const item = placeItem(itemMarkup("<p>Phobos</p>"));
  item.itemKey = "MOON" as ItemKey;
  await item.updateComplete;
  const paragraph = bodyRoot(item).querySelector("p");
  item.itemKey = "VALIDATED" as ItemKey;
  await item.updateComplete;
  const shownAgain = bodyRoot(item).querySelector("p");
  expect(shownAgain?.textContent).toBe("Phobos");
  expect(shownAgain).not.toBe(paragraph);
});

/** player/rendering#Asset URLs renewed while the candidate types */
test("an item given again with renewed asset URLs keeps the focus and what the candidate is typing, and media to play and files to download take the new URLs", async () => {
  const markup = (hour: string) =>
    itemMarkup(
      `<p data-catalog-idref="map"><img src="/v1/assets/${hour}.1a/ast_1" alt="Mars"/><audio src="/v1/assets/${hour}.2b/ast_2"/></p><qti-extended-text-interaction response-identifier="RESPONSE"/>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    );
  const cards = (hour: string) => [
    {
      document: { kind: "item" as const },
      catalog: "map",
      card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="braille"><qti-file-href mime-type="application/x-brf">/v1/assets/${hour}.3c/ast_3/mars.brf</qti-file-href></qti-card>`,
    },
  ];
  const item = placeItem(markup("hour-1"));
  item.catalogCards = cards("hour-1");
  item.supports = turnedOn(["braille"]);
  await item.updateComplete;
  const field = bodyRoot(item)
    .querySelector("provatia-extended-text-interaction")
    ?.shadowRoot?.querySelector("textarea");
  await userEvent.click(field ?? item);
  await userEvent.keyboard("Phobos");
  item.markup = markup("hour-2");
  item.catalogCards = cards("hour-2");
  await item.updateComplete;
  await userEvent.keyboard(" and Deimos");
  expect(
    bodyRoot(item)
      .querySelector("provatia-extended-text-interaction")
      ?.shadowRoot?.querySelector("textarea")?.value,
  ).toBe("Phobos and Deimos");
  await expect
    .poll(() => [
      bodyRoot(item).querySelector("audio")?.src,
      bodyRoot(item)
        .querySelector("[data-download]")
        ?.getAttribute("data-download"),
    ])
    .toEqual([
      "https://kernel.example/v1/assets/hour-2.2b/ast_2",
      "https://kernel.example/v1/assets/hour-2.3c/ast_3/mars.brf",
    ]);
});

test("a recording that started by itself and that the candidate paused stays paused at its place as its URL is renewed", async () => {
  const markup = (grant: string) =>
    itemMarkup(
      `<audio controls="true" autoplay="true"><source src="/v1/assets/${grant}/rot_1/mars.mp3"/></audio>`,
    );
  const item = placeItem(markup("grant-1"));
  await item.updateComplete;
  const audio = bodyRoot(item).querySelector("audio");
  if (audio === null) {
    throw new Error("the item shows no audio");
  }
  // The file is not served; ten seconds of silence stand in for it.
  audio.src = silence(10);
  await expect.poll(() => audio.currentTime).toBeGreaterThan(0);
  audio.pause();
  const reached = audio.currentTime;
  const ready = nextEvent(audio, "canplaythrough");
  item.markup = markup("grant-2");
  await item.updateComplete;
  await ready;
  // A browser starts what plays by itself in the task that says it can play.
  await new Promise(requestAnimationFrame);
  expect(audio.paused).toBe(true);
  // A browser may set a place a microsecond off the one it is given.
  expect(audio.currentTime).toBeCloseTo(reached, 4);
});

test("an image of a picture that has not loaded takes its new URL, and its sources take theirs", async () => {
  const markup = (hour: string) =>
    itemMarkup(
      `<picture><source srcset="/v1/assets/${hour}.1a/ast_1 1x, /v1/assets/${hour}.2b/ast_2 2x"/><img src="/v1/assets/${hour}.3c/ast_3" alt="Mars"/></picture>`,
    );
  const item = placeItem(markup("hour-1"));
  await item.updateComplete;
  item.markup = markup("hour-2");
  await item.updateComplete;
  const urls = () => [
    bodyRoot(item).querySelector("source")?.getAttribute("srcset"),
    bodyRoot(item).querySelector("img")?.getAttribute("src"),
  ];
  await expect
    .poll(urls)
    .toEqual([
      "https://kernel.example/v1/assets/hour-2.1a/ast_1 1x, https://kernel.example/v1/assets/hour-2.2b/ast_2 2x",
      "https://kernel.example/v1/assets/hour-2.3c/ast_3",
    ]);
});

test("the catalog cards of an item show once a part of it that did not load has come", async () => {
  let isOffline = true;
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("provatia-choice-interaction", () =>
      isOffline
        ? Promise.reject(new TypeError("Failed to fetch"))
        : import("../../../src/interactions/choice-interaction.ts"),
    ),
  );
  const item = placeItem(
    itemMarkup(
      `<p data-catalog-idref="moon">Moon</p>${CHOICE_INTERACTION}`,
      RESPONSE_DECLARATION,
    ),
    registry,
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "moon",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>A satellite</qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete.catch(() => undefined);
  isOffline = false;
  item.loadAgain();
  await item.updateComplete;
  expect(
    bodyRoot(item).querySelector("[data-provatia-card]")?.textContent,
  ).toContain("A satellite");
});

test("an interaction that loads after the asset URLs were renewed shows its images by the new ones", async () => {
  let isOffline = true;
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("provatia-choice-interaction", () =>
      isOffline
        ? Promise.reject(new TypeError("Failed to fetch"))
        : import("../../../src/interactions/choice-interaction.ts"),
    ),
  );
  const markup = (hour: string) =>
    itemMarkup(
      `<audio src="/v1/assets/${hour}.1a/ast_1"/>` +
        CHOICE_INTERACTION.replace(
          "<qti-simple-choice",
          `<qti-prompt><img src="/v1/assets/${hour}.2b/ast_2" alt="Mars"/></qti-prompt><qti-simple-choice`,
        ),
      RESPONSE_DECLARATION,
    );
  const item = placeItem(markup("hour-1"), registry);
  await item.updateComplete.catch(() => undefined);
  item.markup = markup("hour-2");
  await item.updateComplete.catch(() => undefined);
  isOffline = false;
  item.loadAgain();
  await expect
    .poll(() =>
      allThroughShadowRoots(bodyRoot(item), "img")[0]?.getAttribute("src"),
    )
    .toBe("https://kernel.example/v1/assets/hour-2.2b/ast_2");
});

test("the file that a card of a passage gives to download takes its new URL at the next question that shows the passage", async () => {
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  const show = async (hour: string) => {
    item.stimuli = [
      {
        identifier: "mars",
        markup: stimulusMarkup('<p data-catalog-idref="map">Mars</p>'),
      },
    ];
    item.catalogCards = [
      {
        document: { kind: "stimulus", index: 0 },
        catalog: "map",
        card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="braille"><qti-file-href mime-type="application/x-brf">/v1/assets/${hour}.1a/ast_1/mars.brf</qti-file-href></qti-card>`,
      },
    ];
    await item.updateComplete;
  };
  item.supports = turnedOn(["braille"]);
  await show("hour-1");
  item.itemKey = "ITEM-2" as ItemKey;
  item.markup = itemMarkup("<p>Question 2</p>");
  await show("hour-2");
  await expect
    .poll(() =>
      item.shadowRoot
        ?.querySelector('[part="stimulus"]')
        ?.shadowRoot?.querySelector("[data-download]")
        ?.getAttribute("data-download"),
    )
    .toBe("https://kernel.example/v1/assets/hour-2.1a/ast_1/mars.brf");
});

/** player/rendering#Files asked for again */
test("the images, recordings, and captions of a question, its passage, its rubric, and their cards that did not load are loaded at the host's word, those of a passage that left once it is back", async () => {
  const unblock = await withoutFile("?awaited");
  const image = "/test/images/canvas.png?awaited";
  const recording = "/gallery/sounds/tone.wav?awaited";
  const files = `<img src="${image}" alt="Canvas"/><audio src="${recording}"/><video src="${recording}"><track kind="captions" srclang="en" src="/test/captions.vtt?awaited" default="default"/></video>`;
  const item = placeItem(
    itemMarkup(`<p data-catalog-idref="card">Mars</p>${files}`),
  );
  item.base = location.origin;
  item.rubricBlocks = [
    `<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body>${files}</qti-content-body></qti-rubric-block>`,
  ];
  const passages = [
    {
      identifier: "passage",
      markup: `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="Moons"><qti-stimulus-body>${files}</qti-stimulus-body></qti-assessment-stimulus>`,
    },
  ];
  item.stimuli = passages;
  item.catalogCards = [
    ["image/png", image],
    ["audio/wav", recording],
  ].map(([type = "", href = ""]) => ({
    document: { kind: "item" },
    catalog: "card",
    card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-file-href mime-type="${type}">${href}</qti-file-href></qti-card>`,
  }));
  item.supports = turnedOn(["linguistic-guidance"]);
  await item.updateComplete;
  /** The files of `scope` that have loaded, and how many it holds. */
  const loaded = (scope: Element) => {
    const all = allThroughShadowRoots(
      scope.shadowRoot ?? scope,
      "img, audio, video, track",
    );
    return [
      all.filter((file) =>
        file instanceof HTMLImageElement
          ? file.naturalWidth > 0
          : file instanceof HTMLTrackElement
            ? file.readyState === HTMLTrackElement.LOADED
            : (file as HTMLMediaElement).readyState > 0,
      ).length,
      all.length,
    ];
  };
  await expect.poll(() => loaded(item)).toEqual([0, 14]);
  const passage = item.shadowRoot?.querySelector('[part="stimulus"]') ?? item;
  item.stimuli = [];
  await item.updateComplete;
  await unblock();
  item.loadAgain();
  await expect.poll(() => loaded(item)).toEqual([10, 10]);
  expect(loaded(passage)).toEqual([0, 4]);
  item.stimuli = passages;
  await item.updateComplete;
  expect(item.shadowRoot?.querySelector('[part="stimulus"]')).toBe(passage);
  await expect.poll(() => loaded(passage)).toEqual([4, 4]);
});

/** player/rendering#Files asked for again */
test("an image that did not load is asked for again at the host's word, and one that did is not", async () => {
  const { origin } = location;
  const item = placeItem(
    itemMarkup(
      `<p><img src="${origin}/test/images/missing.png" alt="Mars"/><img src="${origin}/test/images/canvas.png" alt="Canvas"/></p>`,
    ),
  );
  await item.updateComplete;
  const body = bodyRoot(item);
  const asked = () =>
    [...body.querySelectorAll("img")].map(({ complete }) => complete);
  await expect.poll(asked).toEqual([true, true]);
  const [missing, canvas] = body.querySelectorAll("img");
  let isLoadedAgain = false;
  canvas?.addEventListener("load", () => {
    isLoadedAgain = true;
  });
  const failed = nextEvent(missing ?? item, "error");
  item.loadAgain();
  await failed;
  expect(isLoadedAgain).toBe(false);
});

/** player/rendering#Question whose code does not load */
test("an item whose interaction does not load says so, and shows it once it is asked for again, by the candidate or by the host", async () => {
  let isOffline = true;
  let tries = 0;
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("provatia-choice-interaction", () => {
      tries += 1;
      return isOffline
        ? Promise.reject(new TypeError("Failed to fetch"))
        : import("../../../src/interactions/choice-interaction.ts");
    }),
  );
  const item = placeItem(
    itemMarkup(CHOICE_INTERACTION, RESPONSE_DECLARATION),
    registry,
  );
  const notice = () =>
    item.shadowRoot?.querySelector<HTMLElement>('[part="unloaded"]');
  const { unloaded, retry } = ENGLISH.strings.item;
  await expect.poll(() => notice()?.textContent).toContain(unloaded);
  expect(notice()?.getAttribute("role")).toBe("alert");
  const button = () => notice()?.querySelector("button");
  expect(button()?.textContent.trim()).toBe(retry);

  await userEvent.click(button() ?? item);
  await expect.poll(() => tries).toBe(2);
  // Not loaded this time either, the control has the focus again.
  await expect
    .poll(() => item.shadowRoot?.activeElement?.textContent.trim())
    .toBe(retry);

  isOffline = false;
  await userEvent.click(button() ?? item);
  await expect.poll(() => document.activeElement).toBe(item);
  expect(notice()).toBeNull();
  expect(
    bodyRoot(item).querySelector("provatia-choice-interaction")?.shadowRoot,
  ).not.toBeNull();

  isOffline = true;
  item.markup = itemMarkup(
    `<p>Mars</p>${CHOICE_INTERACTION}`,
    RESPONSE_DECLARATION,
  );
  item.blur();
  await expect.poll(() => notice()?.textContent).toContain(unloaded);
  isOffline = false;
  item.loadAgain();
  await expect.poll(notice).toBeNull();
  await item.updateComplete;
});

/** player/rendering#Name that every object inherits */
test.each(["constructor", "valueOf", "__proto__"])(
  "a response named %s is shown and given as any other",
  async (identifier) => {
    const named = (text: string) => text.replaceAll("RESPONSE", identifier);
    const item = placeItem(
      itemMarkup(named(CHOICE_INTERACTION), named(RESPONSE_DECLARATION)),
    );
    await item.updateComplete;
    const choice = bodyRoot(item)
      .querySelector("provatia-choice-interaction")
      ?.shadowRoot?.querySelector("input");
    const given = nextEvent<ResponseChangedEvent>(
      item,
      ResponseChangedEvent.type,
    );
    choice?.click();
    expect((await given).identifier).toBe(identifier);
  },
);

/**
 * The font family of the token `name`, as an element given it computes it.
 */
function tokenFamily(name: string): string {
  const probe = document.createElement("div");
  probe.style.fontFamily = `var(--provatia-semantic-font-family-${name})`;
  document.body.append(probe);
  const family = getComputedStyle(probe).fontFamily;
  probe.remove();
  return family;
}

/** The first element under `scope` that `selector` matches. */
function found(scope: ParentNode, selector: string): Element {
  const element = scope.querySelector(selector);
  if (element === null) {
    throw new Error(`nothing matches ${selector}`);
  }
  return element;
}

/** The fonts the page has requested, by their files. */
function requestedFonts(): string[] {
  return performance
    .getEntriesByType("resource")
    .map((entry) => entry.name)
    .filter((name) => /\.(woff2?|ttf|otf)(\?|$)/.test(name));
}

/**
 * player/design-system#Japanese item
 */
test("a paragraph in Japanese takes the Japanese family of the tokens, and no font is requested", async () => {
  const { body } = await renderBody(
    itemMarkup(
      `<p xml:lang="ja">だんだん 日本の しゅうかんに きました。</p>${CHOICE_INTERACTION}`,
      RESPONSE_DECLARATION,
    ),
  );
  expect(tokenFamily("japanese")).toContain("Hiragino Sans");
  expect(getComputedStyle(found(body, "p")).fontFamily).toBe(
    tokenFamily("japanese"),
  );
  await document.fonts.ready;
  expect(requestedFonts()).toEqual([]);
});

test("a paragraph in Korean takes the Korean family of the tokens", async () => {
  const { body } = await renderBody(
    itemMarkup('<p xml:lang="ko">다음을 읽고 물음에 답하십시오.</p>'),
  );
  expect(getComputedStyle(found(body, "p")).fontFamily).toBe(
    tokenFamily("korean"),
  );
});

/**
 * player/design-system#Arabic inside an Indonesian item
 */
test("Arabic inside an Indonesian paragraph takes the Arabic family and runs right to left, isolated from the Indonesian words before it", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p xml:lang="id">Bacalah ayat berikut: <span xml:lang="ar" dir="rtl">بِسْمِ اللَّهِ</span></p>',
    ),
  );
  const paragraph = found(body, "p");
  const arabic = found(paragraph, "span");
  expect(arabic.getAttribute("lang")).toBe("ar");
  expect(getComputedStyle(arabic).fontFamily).toBe(tokenFamily("arabic"));
  expect(getComputedStyle(arabic).direction).toBe("rtl");
  expect(getComputedStyle(arabic).unicodeBidi).toBe("isolate");
  expect(getComputedStyle(paragraph).direction).toBe("ltr");
  expect(getComputedStyle(paragraph).fontFamily).toBe(tokenFamily("body"));
  // The first letter, read in logical order, is drawn right of the last.
  const text = arabic.textContent;
  const range = document.createRange();
  range.setStart(arabic.childNodes[0] as Text, 0);
  range.setEnd(arabic.childNodes[0] as Text, 1);
  const first = range.getBoundingClientRect();
  range.setStart(arabic.childNodes[0] as Text, text.length - 1);
  range.setEnd(arabic.childNodes[0] as Text, text.length);
  expect(first.left).toBeGreaterThan(range.getBoundingClientRect().left);
});

/** `markup` of an item that declares `language`. */
function inLanguage(markup: string, language: string): string {
  return markup.replace(" title=", ` xml:lang="${language}" title=`);
}

/** player/design-system#Language that the page alone states */
test("an item without a language takes the family of the page's", async () => {
  const { lang } = document.documentElement;
  onTestFinished(() => {
    document.documentElement.lang = lang;
  });
  document.documentElement.lang = "ja";
  const { body } = await renderBody(itemMarkup("<p>火星</p>"));
  expect(getComputedStyle(found(body, "p")).fontFamily).toBe(
    tokenFamily("japanese"),
  );
});

/** player/design-system#Passage in another language than its item */
test("an item in Indonesian and its passage in Arabic each take the family of their own language", async () => {
  const item = placeItem(inLanguage(itemMarkup("<p>Bacalah.</p>"), "id"));
  item.stimuli = [
    {
      identifier: "passage-1",
      markup: stimulusMarkup("<p>بِسْمِ اللَّهِ</p>").replace(
        'xml:lang="en"',
        'xml:lang="ar"',
      ),
    },
  ];
  await item.updateComplete;
  const passage = item.shadowRoot?.querySelector('[part="stimulus"]');
  if (!passage?.shadowRoot) {
    throw new Error("the item shows no passage");
  }
  expect(getComputedStyle(found(passage.shadowRoot, "p")).fontFamily).toBe(
    tokenFamily("arabic"),
  );
  expect(getComputedStyle(found(bodyRoot(item), "p")).fontFamily).toBe(
    tokenFamily("body"),
  );
});

/** player/design-system#Question and feedback in Arabic */
test("the prompt of an item in Arabic and the title of its feedback have the line height of its other text", async () => {
  const { item, body } = await renderBody(
    inLanguage(
      withModalFeedback(
        `<p>اقرأ</p>${CHOICE_INTERACTION.replace(">", "><qti-prompt>بِسْمِ اللَّهِ</qti-prompt>")}`,
      ),
      "ar",
    ),
  );
  const feedback = (await modalFeedbackDialog(item))?.querySelector(
    ".sections > *",
  )?.shadowRoot;
  if (!feedback) {
    throw new Error("the item shows no feedback");
  }
  const ratio = (shown: Element) => {
    const { fontSize, lineHeight } = getComputedStyle(shown);
    return Number.parseFloat(lineHeight) / Number.parseFloat(fontSize);
  };
  const text = ratio(found(body, "p"));
  expect(text).toBeCloseTo(1.8);
  expect(ratio(found(body, '[slot="prompt"]'))).toBeCloseTo(text);
  expect(ratio(found(feedback, "h2"))).toBeCloseTo(text);
});

/** player/rendering#Font of a content stylesheet in an Arabic item */
test.each(["ja", "ko", "ar"])(
  "a stylesheet of an item in %s sets the font and the line height of a box and of the paragraph in it",
  async (language) => {
    const item = placeItem(
      inLanguage(
        itemMarkup(
          '<div class="passage"><p>text</p></div>',
          '<qti-stylesheet href="/test/passage.css" type="text/css"/>',
        ),
        language,
      ),
    );
    // The test's server serves the stylesheet.
    item.base = location.origin;
    await item.updateComplete;
    const styles = (selector: string) => {
      const { fontFamily, lineHeight } = getComputedStyle(
        found(bodyRoot(item), selector),
      );
      return { fontFamily, lineHeight };
    };
    await expect
      .poll(() => styles(".passage"))
      .toEqual({ fontFamily: "Georgia", lineHeight: "48px" });
    expect(styles("p")).toEqual(styles(".passage"));
  },
);

/** At twice the text size wider than a phone in every font. */
const LONG_WORD = "mempertanggungjawabkannya";

/** A set of a match interaction that holds `word` alone. */
function matchSet(word: string): string {
  return `<qti-simple-match-set><qti-simple-associable-choice identifier="${word}" match-max="1">${word}</qti-simple-associable-choice></qti-simple-match-set>`;
}

/** player/design-system#Word wider than the screen */
test.for([
  ["the text", `<p>${LONG_WORD}</p>`],
  [
    "a prompt",
    `<qti-extended-text-interaction response-identifier="RESPONSE"><qti-prompt>${LONG_WORD}</qti-prompt></qti-extended-text-interaction>`,
  ],
  [
    "a choice",
    `<qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">${LONG_WORD}</qti-simple-choice></qti-choice-interaction>`,
  ],
  [
    "an entry to match",
    `<qti-match-interaction response-identifier="RESPONSE">${matchSet(LONG_WORD)}${matchSet("B")}</qti-match-interaction>`,
  ],
  [
    "a match",
    `<qti-match-interaction response-identifier="RESPONSE">${matchSet("A")}${matchSet(LONG_WORD)}</qti-match-interaction>`,
  ],
  [
    "a choice for a gap",
    `<qti-gap-match-interaction response-identifier="RESPONSE"><qti-gap-text identifier="A" match-max="1">${LONG_WORD}</qti-gap-text><p><qti-gap identifier="G"/></p></qti-gap-match-interaction>`,
  ],
  [
    "the button that ends the attempt",
    `<p><qti-end-attempt-interaction response-identifier="RESPONSE" title="${LONG_WORD}"/></p>`,
  ],
] as const)(
  "with its text at twice its size on a screen 320 pixels wide, %s breaks a word that is wider",
  async ([, body]) => {
    await resizeViewport(320, 640);
    const root = document.documentElement;
    root.style.fontSize = "200%";
    onTestFinished(() => {
      root.style.fontSize = "";
    });
    await renderBody(itemMarkup(body));
    expect(root.scrollWidth).toBe(root.clientWidth);
  },
);
