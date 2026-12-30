/** What staff alone read of a question: its title, and that of its passage. */
import { whenShown } from "@provatia/browser-testing/shadow-roots";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { commands } from "vitest/browser";

import "../../src/index.ts";
import {
  checkAnswers,
  held,
  noticesOf,
  placePlayer,
  textOf,
} from "./placed-player.ts";

/** The answer, which the titles of the question and of its passage tell. */
const ANSWER = "Phobos";

/** What the passage says. */
const PASSAGE = "rises in the west";

/** player/shell#Title that tells the answer */
test(
  "neither the title of a question nor that of its passage is in the page or its accessibility tree, with the question, its time, the list, the page before the end, or the review",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await commands.startToldQuestion();
    const element = placePlayer(candidateSessionToken);
    await expect.poll(() => held(element)).toContain(PASSAGE);
    const { notices } = ENGLISH.strings;
    expect(textOf(element, '[part="time"]')).toMatch(/^Question 1 00:0\d$/);
    expect(noticesOf(element).join(" ")).toMatch(
      /\b[1-5] seconds? left for question 1\./,
    );
    expect(held(element)).not.toContain(ANSWER);
    await expect
      .poll(() => noticesOf(element), { timeout: LIMIT_WAIT_MILLISECONDS })
      .toContain(notices.ended("question 1"));
    expect(held(element)).not.toContain(ANSWER);

    const place = await whenShown(element, '[part="place"]');
    place.click();
    await whenShown(element, '[part="list"]');
    expect(held(element)).not.toContain(ANSWER);
    place.click();

    const page = await checkAnswers(element);
    expect(held(element)).not.toContain(ANSWER);

    (await whenShown(page, '[part="end-test"]')).click();
    await whenShown(element, "provatia-review");
    await expect.poll(() => held(element)).toContain(PASSAGE);
    expect(held(element)).not.toContain(ANSWER);
  },
);
