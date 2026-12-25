/**
 * The axe-core rules of WCAG 2.2 level AA run on the rendering of the
 * fixtures of `conformance/fixtures/rendering/suppressed-speech/`, whose
 * content suppresses speech for screen readers on every element that
 * carries `data-qti-suppress-tts`, interactions and choices among them.
 * Each item is shown without the roles and ARIA attributes its content
 * declares, which those fixtures give every element as content may, and
 * which content alone answers for, so that what fails is the player's.
 */
import { WCAG_TAGS, wcagFindings } from "@provatia/browser-testing/wcag";
import axe from "axe-core";
import { beforeAll, expect, test } from "vitest";
import { commands } from "vitest/browser";

import { ACCEPTED_INCOMPLETE } from "../wcag.ts";
import {
  type Presentation,
  presentation,
  RENDERING_FIXTURES,
  responsesOf,
} from "./fixtures.ts";
import { mediaSettled } from "./observations.ts";
import { show } from "./shown.ts";

/** The fixtures whose rendering is checked. */
const SUPPRESSED_SPEECH = "rendering/suppressed-speech/";

/**
 * `markup`, a QTI document, without the roles and ARIA attributes it
 * declares.
 */
function withoutDeclaredAria(markup: string): string {
  const document = new DOMParser().parseFromString(markup, "application/xml");
  for (const element of document.getElementsByTagName("*")) {
    for (const { name } of [...element.attributes]) {
      if (name === "role" || name.startsWith("aria-")) {
        element.removeAttribute(name);
      }
    }
  }
  return new XMLSerializer().serializeToString(document);
}

/** `shown` with no role or ARIA attribute its content declares. */
function withoutContentAria(shown: Presentation): Presentation {
  return {
    ...shown,
    markup:
      shown.markup === undefined
        ? undefined
        : withoutDeclaredAria(shown.markup),
    stimuli: shown.stimuli.map((stimulus) => ({
      ...stimulus,
      markup: withoutDeclaredAria(stimulus.markup),
    })),
    rubricBlocks: shown.rubricBlocks.map(withoutDeclaredAria),
  };
}

// The kernel's stand-in serves the files the fixtures' content loads.
beforeAll(async () => {
  await commands.standIn();
});

for (const { id, fixture } of RENDERING_FIXTURES.filter(({ id }) =>
  id.startsWith(SUPPRESSED_SPEECH),
)) {
  /** player/accessibility#Suppression on a choice */
  test(`${id}: the player's rendering meets WCAG 2.2 level AA where speech is suppressed for screen readers`, async () => {
    const { page, item } = await show(
      fixture,
      withoutContentAria(presentation(id, fixture)),
      responsesOf(fixture),
      true,
    );
    try {
      await mediaSettled();
      const results = await axe.run(item, {
        runOnly: { type: "tag", values: WCAG_TAGS },
      });
      expect(wcagFindings(results, ACCEPTED_INCOMPLETE)).toEqual([]);
    } finally {
      page.remove();
    }
  });
}
