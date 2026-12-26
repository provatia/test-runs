/**
 * The axe-core rules of WCAG 2.2 level AA run on the rendering of the
 * fixtures of `conformance/fixtures/rendering/suppressed-speech/`, whose
 * content suppresses speech for screen readers on every element that
 * carries `data-qti-suppress-tts`, interactions and choices among them.
 */
import { WCAG_TAGS, wcagFindings } from "@provatia/browser-testing/wcag";
import axe from "axe-core";
import { beforeAll, expect, test } from "vitest";
import { commands } from "vitest/browser";

import { ACCEPTED_INCOMPLETE } from "../wcag.ts";
import { presentation, RENDERING_FIXTURES, responsesOf } from "./fixtures.ts";
import { mediaSettled } from "./observations.ts";
import { show } from "./shown.ts";

/** The fixtures whose rendering is checked. */
const SUPPRESSED_SPEECH = "rendering/suppressed-speech/";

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
      presentation(id, fixture),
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
