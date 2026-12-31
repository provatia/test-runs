import {
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import { expect, onTestFinished, test } from "vitest";
import { cdp, commands } from "vitest/browser";

import "../../src/index.ts";
import { checkAnswers, placePlayer, textOf } from "./placed-player.ts";

/**
 * The seconds from the start of a test at which its part `math` closes and
 * `english` opens: ample for the player to open the attempt and the
 * candidate to end `math` before, on a loaded machine.
 */
const TURN_SECONDS = 12;

/** player/shell#Next part not yet open */
test(
  "a candidate who ends a part before the next opens is shown the next part, when it opens, and the time until then, and then its first question with the focus on it",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    await cdp().send("Emulation.setTimezoneOverride", {
      timezoneId: "Asia/Jakarta",
    });
    onTestFinished(async () => {
      await cdp().send("Emulation.setTimezoneOverride", { timezoneId: "" });
    });
    const { candidateSessionToken, englishOpensAt } =
      await commands.startScheduledAttempt(-1, TURN_SECONDS);
    const element = placePlayer(candidateSessionToken);
    await whenShown(element, '[slot="prompt"]');
    (
      await whenShown(await checkAnswers(element), '[part="end-test-part"]')
    ).click();

    const schedule = await whenShown(element, "provatia-part-schedule");
    const title = await whenShown(schedule, "h2");
    await expect.poll(() => focusedElement()).toBe(title);
    expect(textOf(schedule, "h2")).toBe("Bahasa Inggris");
    const opensAt = new Intl.DateTimeFormat("en", {
      timeStyle: "short",
      hourCycle: "h23",
      timeZone: "Asia/Jakarta",
    }).format(new Date(englishOpensAt));
    expect(textOf(schedule, "p")).toBe(`Opens at ${opensAt} WIB`);
    expect(textOf(schedule, ".left")).toMatch(
      /^00:(?:0\d|1[0-2]) until it opens$/,
    );

    await expect
      .poll(() => textOf(element, '[slot="prompt"]'), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe("Which planet is the largest?");
    expect(textOf(schedule, '[role="status"]')).toBe(
      "The part “Bahasa Inggris” is open.",
    );
    await expect
      .poll(() => focusedElement()?.getAttribute("part"))
      .toBe("item");
  },
);

/** player/shell#Candidate who missed a part */
test("a candidate who starts after a part closed is told, before the first question of the next, that it closed and that no time is added for it", async () => {
  const { candidateSessionToken } = await commands.startScheduledAttempt(
    -120,
    -60,
  );
  const element = placePlayer(candidateSessionToken);
  await expect
    .poll(() => textOf(element, '[slot="prompt"]'))
    .toBe("Which planet is the largest?");
  const schedule = await whenShown(element, "provatia-part-schedule");
  await expect
    .poll(() => textOf(schedule, ".provatia-notice"))
    .toBe(
      "Closed before you started: Matematika Dasar. No time is added for it.",
    );
  const question = await whenShown(element, "provatia-item");
  expect(
    schedule.compareDocumentPosition(question) &
      Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
});
