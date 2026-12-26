/**
 * Code of the item renderer that does not load until the connection is back,
 * in a file of its own: Vitest gives each file a page, where no other test has
 * loaded that code. No test here loads code that another blocks.
 */
import type { HighlightId } from "@provatia/attempt-controller";
import { nextEvent } from "@provatia/browser-testing/events";
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { ItemKey, ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  CHOICE_INTERACTION,
  itemMarkup,
  RESPONSE_DECLARATION,
} from "../../../samples/items.ts";
import {
  RenderingFailedEvent,
  ResponseChangedEvent,
} from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { ENGLISH, INDONESIAN } from "../../../src/locales/index.ts";
import { withoutFile } from "../../blocked-files.ts";
import { bodyRoot, placeInPage, placeItem } from "../../placed-item.ts";
import { silence } from "../../silence.ts";
import { standInImages } from "../../stand-in-images.ts";

test("the highlights whose words did not load are drawn once they do, by the same code", async () => {
  const unblock = await withoutFile("/locales/highlights-english");
  const item = placeItem(itemMarkup("<p>Mars has two moons</p>"));
  item.itemKey = "I1" as ItemKey;
  const failed = nextEvent(item, RenderingFailedEvent.type);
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
  await failed;
  await unblock();
  item.loadAgain();
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("mark")?.textContent).toBe("two moons");
  // The styles of the highlights, which their code holds in the renderer once.
  expect(item.shadowRoot?.querySelectorAll("style")).toHaveLength(1);
});

/** A formula, of which the item renderer shows nothing until its code loads. */
const FORMULA =
  '<p><math xmlns="http://www.w3.org/1998/Math/MathML"><mn>687</mn></math></p>';

/** What says that a part of the question did not load, while `item` shows it. */
function notice(item: HTMLElement): Element | null | undefined {
  return item.shadowRoot?.querySelector('[part="unloaded"]');
}

/** player/rendering#Question whose code does not load */
test("a formula in the question, a stimulus, a rubric block, or feedback that does not load is told, and shown once it is asked for again", async () => {
  const unblock = await withoutFile("/src/content/mathml");
  const inQuestion = placeItem(itemMarkup(FORMULA));
  const inStimulus = placeItem(itemMarkup("<p>How long is a year?</p>"));
  inStimulus.stimuli = [
    {
      identifier: "year",
      markup: `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="year" title="Year"><qti-stimulus-body>${FORMULA}</qti-stimulus-body></qti-assessment-stimulus>`,
    },
  ];
  const inRubric = placeItem(itemMarkup("<p>How long is a year?</p>"));
  inRubric.rubricBlocks = [
    `<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body>${FORMULA}</qti-content-body></qti-rubric-block>`,
  ];
  const inFeedback = placeItem(
    itemMarkup(
      "<p>How long is a year?</p>",
      "",
      `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="year"><qti-content-body>${FORMULA}</qti-content-body></qti-modal-feedback>`,
    ),
  );
  inFeedback.readOnly = true;
  const items = [inQuestion, inStimulus, inRubric, inFeedback];
  const ofTest = document.createElement("provatia-test-feedback");
  ofTest.locale = ENGLISH;
  ofTest.base = "https://kernel.example";
  const ofItem = document.createElement("provatia-modal-feedback");
  ofItem.locale = ENGLISH;
  ofItem.base = "https://kernel.example";
  const told = [ofTest, ofItem].map((element) =>
    nextEvent(element, RenderingFailedEvent.type),
  );
  ofTest.feedback = [
    `<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="PART" show-hide="show" identifier="done"><qti-content-body>${FORMULA}</qti-content-body></qti-test-feedback>`,
  ];
  ofItem.markup = inFeedback.markup;
  placeInPage(ofTest);
  placeInPage(ofItem);
  await Promise.all(told);
  for (const item of items) {
    await expect.poll(() => notice(item)?.role).toBe("alert");
  }
  await unblock();
  for (const shown of [...items, ofTest, ofItem]) {
    shown.loadAgain();
    await shown.updateComplete;
    expect(notice(shown)).toBeNull();
    await expect
      .poll(() => findThroughShadowRoots(shown, "math")?.textContent)
      .toBe("687");
  }
});

/** The item view's stimulus of an audio, `src`, which plays by itself if at all. */
function listening(src: string): { identifier: string; markup: string } {
  return {
    identifier: "listening",
    markup: `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="listening" title="Listening"><qti-stimulus-body><audio src="${src}"/></qti-stimulus-body></qti-assessment-stimulus>`,
  };
}

/** player/rendering#Part that comes while the candidate is at work */
test("the volume of a recording that did not load comes beside it as it plays on, while the candidate types, also in the next question", async () => {
  const unblock = await withoutFile("/src/content/volume-control");
  const written = itemMarkup(
    '<qti-extended-text-interaction response-identifier="RESPONSE"/>',
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
  );
  const item = placeItem(written);
  item.itemKey = "I1" as ItemKey;
  item.stimuli = [listening("/listening.wav")];
  await expect.poll(() => notice(item)?.role).toBe("alert");
  const audio = findThroughShadowRoots(item, "audio") as HTMLAudioElement;
  audio.src = silence(10);
  const field = () =>
    findThroughShadowRoots(item, "textarea") as HTMLTextAreaElement;
  await expect.poll(field).toBeDefined();
  // A browser plays once a person has pressed in the page.
  await userEvent.click(field());
  await audio.play();

  // The next question refers to the same stimulus, and tells of it as well.
  item.itemKey = "I2" as ItemKey;
  item.markup = written.replace("<qti-item-body>", "<qti-item-body><p>2</p>");
  await expect.poll(() => bodyRoot(item).textContent).toContain("2");
  await expect.poll(() => notice(item)?.role).toBe("alert");
  await expect.poll(field).toBeDefined();
  const typedIn = field();
  await userEvent.click(typedIn);
  await userEvent.keyboard("Phobos");

  await unblock();
  item.loadAgain();
  await item.updateComplete;
  expect(notice(item)).toBeNull();
  expect(
    findThroughShadowRoots(item, "provatia-volume-control")?.shadowRoot,
  ).not.toBeNull();
  expect(findThroughShadowRoots(item, "audio")).toBe(audio);
  expect(audio.paused).toBe(false);
  await userEvent.keyboard(" and Deimos");
  expect(field()).toBe(typedIn);
  expect(typedIn.value).toBe("Phobos and Deimos");
});

/** player/rendering#Part of an interaction's own content that does not load */
test("the control that starts a recording in a prompt is told each time it does not load, and comes the third time", async () => {
  const unblock = await withoutFile("/src/content/media-start");
  const item = placeItem(
    itemMarkup(
      CHOICE_INTERACTION.replace(
        "<qti-simple-choice",
        '<qti-prompt><audio src="/missing.wav" autoplay="true"/></qti-prompt><qti-simple-choice',
      ),
      RESPONSE_DECLARATION,
    ),
  );
  const told: string[] = [];
  item.addEventListener(RenderingFailedEvent.type, ({ error }) => {
    told.push(error.name);
  });
  const retry = () => notice(item)?.querySelector("button");
  await expect.poll(retry).toBeDefined();
  expect(told).toHaveLength(1);
  await userEvent.click(retry() as Element);
  await expect.poll(() => told.length).toBe(2);
  await expect.poll(() => item.shadowRoot?.activeElement).toBe(retry());

  await unblock();
  await userEvent.click(retry() as Element);
  await expect.poll(() => document.activeElement).toBe(item);
  expect(notice(item)).toBeNull();
  await expect
    .poll(() =>
      findThroughShadowRoots(item, "provatia-media-start")
        ?.shadowRoot?.querySelector("button")
        ?.textContent.trim(),
    )
    .toBe(ENGLISH.strings.media.play);
  expect(told).toHaveLength(2);
});

/** player/rendering#Question whose code does not load */
test("a formula put on a picture stands as … until the code that writes it can be loaded, which the item tells", async () => {
  const unblock = await withoutFile("/src/interactions/formula-names");
  const item = placeItem(
    itemMarkup(
      '<qti-graphic-gap-match-interaction response-identifier="RESPONSE"><img src="/map.svg" alt="A map of Mars" width="400" height="300"/><qti-gap-text identifier="HALF" match-max="1"><math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math></qti-gap-text><qti-associable-hotspot identifier="H" shape="rect" coords="0,0,400,300" match-max="1"/></qti-graphic-gap-match-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
    ),
  );
  item.responses = {
    ["RESPONSE" as ResponseId]: { list: { directedPair: [["HALF", "H"]] } },
  };
  await expect.poll(() => notice(item)?.role).toBe("alert");
  const component = bodyRoot(item).querySelector(
    "provatia-graphic-gap-match-interaction",
  );
  if (component === null) {
    throw new Error("the item shows no graphic gap match interaction");
  }
  await standInImages(component);
  const held = () =>
    component.shadowRoot?.querySelector(".held text")?.textContent;
  await expect.poll(held).toBe("…");
  await unblock();
  item.loadAgain();
  await expect.poll(held).toBe("1/2");
});

/** player/rendering#Question whose code does not load */
test("a written answer kept in its box whose controls do not load is told, and takes typing once they do", async () => {
  const unblock = await withoutFile("/written-answer-editing");
  const item = placeItem(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" data-clipboard="interaction"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  await expect.poll(() => notice(item)?.role).toBe("alert");
  const field = () =>
    findThroughShadowRoots(item, "textarea") as HTMLTextAreaElement | undefined;
  await expect.poll(() => field()?.readOnly).toBe(true);
  await unblock();
  item.loadAgain();
  await item.updateComplete;
  expect(notice(item)).toBeNull();
  await expect.poll(() => field()?.readOnly).toBe(false);
});

/** player/rendering#Question whose code does not load */
test.each([
  ["the code", "/src/item/final-answer", ENGLISH],
  ["the words", "/src/locales/final-answer-indonesian", INDONESIAN],
])(
  "an option is no final answer until %s of its confirmation can be loaded, which the item tells",
  async (_, module, locale) => {
    const unblock = await withoutFile(module);
    const item = placeItem(
      itemMarkup(CHOICE_INTERACTION, RESPONSE_DECLARATION),
    );
    item.locale = locale;
    item.finalOnceChosen = true;
    const given: unknown[] = [];
    item.addEventListener(ResponseChangedEvent.type, (event) => {
      given.push(event.value);
    });
    await expect.poll(() => notice(item)?.role).toBe("alert");
    const choose = () => findThroughShadowRoots(item, "input")?.click();
    choose();
    expect(given).toEqual([]);
    await unblock();
    item.loadAgain();
    await item.updateComplete;
    expect(notice(item)).toBeNull();
    choose();
    await item.updateComplete;
    expect(
      findThroughShadowRoots(item, '[part="final-answer"] button'),
    ).toBeDefined();
    expect(given).toEqual([]);
  },
);
