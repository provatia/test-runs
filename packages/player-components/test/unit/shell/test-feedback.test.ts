// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { nextEvent } from "@provatia/browser-testing/events";
import { expect, test } from "vitest";

import {
  defaultRegistry,
  InvalidItemMarkupError,
  type ProvatiaTestFeedback,
  Registry,
  RenderingFailedEvent,
} from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { INDONESIAN, INDONESIAN_LATER } from "../../../src/locales/index.ts";
import { placeInPage } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** The markup of test feedback titled `title`, whose content is `content`. */
function feedbackMarkup(content: string, title?: string): string {
  return `<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="PART_ONE" show-hide="show" identifier="complete"${title === undefined ? "" : ` title="${title}"`}><qti-content-body>${content}</qti-content-body></qti-test-feedback>`;
}

/** The test feedback component showing `feedback`, once rendered. */
async function placeTestFeedback(feedback: readonly string[]) {
  const element = document.createElement("provatia-test-feedback");
  element.base = "https://kernel.example";
  element.feedback = feedback;
  placeInPage(element);
  await element.updateComplete;
  return element;
}

/** The shadow roots of the feedback `element` shows, one for each. */
function rootsOf(element: ProvatiaTestFeedback): ShadowRoot[] {
  return [
    ...(element.shadowRoot?.querySelectorAll('[part="feedback"] > div') ?? []),
  ]
    .map(({ shadowRoot }) => shadowRoot)
    .filter((root) => root !== null);
}

/**
 * player/rendering#Test feedback
 */
test("each test feedback is shown in a section of its own, its title as a heading, in a region labelled as feedback", async () => {
  const element = await placeTestFeedback([
    feedbackMarkup("<p>Part 1 complete</p>", "Part 1"),
    feedbackMarkup(
      '<p><img src="/v1/assets/grant/root/star.png" alt="A star"/></p>',
    ),
  ]);
  const region = element.shadowRoot?.querySelector('[part="feedback"]');
  const label = region?.querySelector(
    `#${region.getAttribute("aria-labelledby") ?? ""}`,
  );
  expect(label?.textContent.trim()).toBe("Feedback");
  expect(label?.getAttribute("lang")).toBe("en");
  const sections = rootsOf(element);
  expect(
    sections.map((section) => section.querySelector("h2")?.textContent),
  ).toEqual(["Part 1", undefined]);
  expect(sections[0]?.querySelector("p")?.textContent).toBe("Part 1 complete");
  expect(sections[1]?.querySelector("img")?.getAttribute("src")).toBe(
    "https://kernel.example/v1/assets/grant/root/star.png",
  );
});

test("new lists of the same feedback and catalog cards leave the feedback shown", async () => {
  const markup = feedbackMarkup("<p>Part 1 complete</p>");
  const element = await placeTestFeedback([markup]);
  const paragraph = rootsOf(element)[0]?.querySelector("p");
  expect(paragraph?.textContent).toBe("Part 1 complete");
  element.feedback = [markup];
  element.catalogCards = [];
  await element.updateComplete;
  expect(rootsOf(element)[0]?.querySelector("p")).toBe(paragraph);
});

test("the region's label comes from the locale, marked with its language", async () => {
  const element = document.createElement("provatia-test-feedback");
  element.base = "https://kernel.example";
  element.locale = INDONESIAN;
  element.feedback = [feedbackMarkup("<p>Bagian 1 selesai</p>")];
  placeInPage(element);
  await element.updateComplete;
  const label = element.shadowRoot?.querySelector("#label");
  expect(label?.textContent.trim()).toBe(INDONESIAN_LATER.feedback.label);
  expect(label?.getAttribute("lang")).toBe("id");
});

test("the feedback's content is rendered with the component's locale", async () => {
  const registry = new Registry(defaultRegistry);
  registry.define("qti-content-body", (_element, context) => {
    const language = document.createElement("output");
    language.textContent = context.locale.language;
    return language;
  });
  const element = document.createElement("provatia-test-feedback");
  element.base = "https://kernel.example";
  element.registry = registry;
  element.locale = INDONESIAN;
  element.feedback = [feedbackMarkup("<p>Bagian 1 selesai</p>")];
  placeInPage(element);
  await element.updateComplete;
  expect(
    rootsOf(element)[0]?.querySelector("section output")?.textContent,
  ).toBe("id");
});

test("test feedback whose markup cannot be shown is reported, and nothing is shown", async () => {
  const element = document.createElement("provatia-test-feedback");
  element.base = "https://kernel.example";
  element.feedback = ["<qti-rubric-block/>"];
  const reported = nextEvent<RenderingFailedEvent>(
    element,
    RenderingFailedEvent.type,
  );
  placeInPage(element);
  expect((await reported).error).toBeInstanceOf(InvalidItemMarkupError);
  await element.updateComplete;
  expect(element.shadowRoot?.childElementCount).toBe(0);
});

/** player/accessibility#Test feedback with supports */
test("test feedback takes the text size and the captions the supports ask for", async () => {
  const element = await placeTestFeedback([
    feedbackMarkup(
      '<p>Complete</p><video width="320" height="180"><track kind="captions" src="en.vtt" srclang="en"/></video>',
    ),
  ]);
  const size = () =>
    Number.parseFloat(
      getComputedStyle(rootsOf(element)[0]?.querySelector("p") ?? element)
        .fontSize,
    );
  const before = size();
  element.supports = turnedOn(
    ["text-appearance", "captions"],
    "<text-appearance><font-size>24</font-size></text-appearance>",
  );
  await element.updateComplete;
  expect(size()).toBe(2 * before);
  const video = rootsOf(element)[0]?.querySelector("video");
  expect([...(video?.textTracks ?? [])].map(({ mode }) => mode)).toEqual([
    "showing",
  ]);
});
