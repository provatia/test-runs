/**
 * Code of the item renderer that does not load until the connection is back,
 * in a file of its own: Vitest gives each file a page, where no other test has
 * loaded that code. No test here loads code that another blocks.
 */
import type { HighlightId } from "@provatia/attempt-controller";
import { nextEvent } from "@provatia/browser-testing/events";
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { ItemKey } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { RenderingFailedEvent } from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { withoutModule } from "../../blocked-modules.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { silence } from "../../silence.ts";

test("the highlights whose words did not load are drawn once they do, by the same code", async () => {
  const unblock = await withoutModule("/locales/highlights-english");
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
  const unblock = await withoutModule("/src/content/mathml");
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
  document.body.append(ofTest, ofItem);
  await Promise.all(told);
  ofTest.remove();
  ofItem.remove();
  for (const item of items) {
    await expect.poll(() => notice(item)?.role).toBe("alert");
  }
  await unblock();
  for (const item of items) {
    item.loadAgain();
    await item.updateComplete;
    expect(notice(item)).toBeNull();
    expect(findThroughShadowRoots(item, "math")?.textContent).toBe("687");
  }
});

test("a stimulus whose recording plays stays as it is where another part of it is asked for again", async () => {
  const unblock = await withoutModule("/src/content/volume-control");
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.stimuli = [
    {
      identifier: "listening",
      markup:
        '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="listening" title="Listening"><qti-stimulus-body><audio src="/listening.wav"/></qti-stimulus-body></qti-assessment-stimulus>',
    },
  ];
  await expect.poll(() => notice(item)?.role).toBe("alert");
  const audio = findThroughShadowRoots(item, "audio") as HTMLAudioElement;
  audio.src = silence(10);
  // A browser plays once a person has pressed in the page.
  await userEvent.click(item);
  await audio.play();
  await unblock();
  item.loadAgain();
  await item.updateComplete;
  expect(findThroughShadowRoots(item, "audio")).toBe(audio);
  expect(audio.paused).toBe(false);
  expect(notice(item)).toBeNull();
});

/** player/rendering#Question whose code does not load */
test("a written answer kept in its box whose controls do not load is told, and takes typing once they do", async () => {
  const unblock = await withoutModule("/written-answer-editing");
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
