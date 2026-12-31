import { expect } from "@playwright/test";
import { ENGLISH as PLAYER_ENGLISH } from "@provatia/player-components/locales";
import { endTest } from "@provatia/player-testing/end-test";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage } from "../page.ts";
import {
  answerFirst,
  close,
  enterCode,
  LABELS,
  publishedExamination,
  sectionScores,
  startAttempt,
  terminate,
  test,
} from "./support.ts";

/**
 * platform/candidate-interface#Score at the end
 * platform/candidate-interface#Result awaiting a mark
 * platform/candidate-interface#Score of a part not taken
 */
test("an attempt whose result is released as it ends shows the outcomes under their labels on the end page, the total as awaiting its mark and one that holds no value not at all, which the same code shows again before the close", async ({
  page,
}) => {
  const examination = await publishedExamination("score", {
    archive: sectionScores(),
    results_released: "at_completion",
  });
  await startAttempt(page, examination);
  await answerFirst(page);
  await page.locator('[part="next"]').click();
  await expect(page.getByText("2 of 4", { exact: true })).toBeVisible();
  await page.locator('[part="next"]').click();
  await page
    .getByRole("textbox", { name: "Why is Mars red?" })
    .fill("Iron oxide in its dust");
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();

  await endTest(page);

  await expectPage(page, ENGLISH.end.allSaved(ENGLISH.end.ended));
  await expect(page.locator(".total")).toHaveText(
    new RegExp(`^\\s*Total\\s+${ENGLISH.result.awaitsMark}\\s*$`),
  );
  await expect(page.locator(".values dt")).toHaveText(
    LABELS.slice(1).map(([, label]) => label),
  );
  await expect(page.locator(".values dd")).toHaveText([
    /^95\s+of 150$/,
    /^115\s+of 175$/,
    /^202\s+of 225$/,
  ]);
  await expect(
    page.getByRole("main").getByText(ENGLISH.result.awaitingMarks),
  ).toBeVisible();
  await expect(page.getByText(ATTEMPT_STRINGS.en.mayClose)).toHaveCount(0);
  await expect(page.getByText(/rank/i)).toHaveCount(0);

  await enterCode(page, examination.accessCode);
  await expectPage(page, examination.title);
  await expect(page.locator(".total")).toContainText(ENGLISH.result.awaitsMark);
  // The large line is a score's alone.
  await expect(page.locator(".score")).toHaveCount(0);
});

test("an answer typed after the end is not said to be saved", async ({
  page,
}) => {
  const field = page.getByRole("textbox", { name: "Why is Mars red?" });
  // The page hears of the end only once the candidate has typed past it.
  await page.route(/\/state\?/, async (route) => {
    const response = await route.fetch();
    const { state } = (await response.json()) as { state: string };
    if (state === "completed") {
      await field.pressSequentially(" And");
    }
    await route.fulfill({ response });
  });
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await page.locator('[part="next"]').click();
  await expect(page.getByText("2 of 4", { exact: true })).toBeVisible();
  await page.locator('[part="next"]').click();
  await field.pressSequentially("Its dust holds iron.");
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();

  await terminate(examination);

  // What ended the attempt may reach the page after the refusal of the save.
  await expect(page.getByText(ENGLISH.end.savedKept)).toBeVisible();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    new RegExp(`^(${ENGLISH.end.terminated}|${ENGLISH.end.over})$`),
  );
});

/** platform/candidate-interface#Attempt that ends while its page is offline */
test("an attempt that ends while its page is offline names the question whose last change may not be saved, and leaves no answer on the device", async ({
  context,
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await answerFirst(page);
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await context.setOffline(true);
  await page.getByRole("radio").last().check();
  await expect(page.getByText("Saved", { exact: true })).toHaveCount(0);

  await terminate(examination);
  await context.setOffline(false);

  await expectPage(page, ENGLISH.end.terminated);
  await expect(
    page.getByText(
      PLAYER_ENGLISH.strings.notices.unsaved.unconfirmed({ first: 1, last: 1 }),
    ),
  ).toBeVisible();
  const held = await page.evaluate(
    () =>
      new Promise<unknown[]>((resolve, reject) => {
        const opening = indexedDB.open("provatia-saves");
        opening.onerror = () => reject(new Error("no database"));
        opening.onsuccess = () => {
          const saves = opening.result
            .transaction("saves")
            .objectStore("saves");
          const reading = saves.getAll();
          reading.onsuccess = () => resolve(reading.result);
        };
      }),
  );
  expect(JSON.stringify(held)).not.toContain('"base"');
});

/** platform/candidate-interface#Attempt terminated by the close */
test("an attempt the close of the examination terminates says that the examination is over, and a reload asks for the access code again", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);

  await close(examination);

  const { allSaved, over } = ENGLISH.end;
  await expectPage(page, allSaved(over));
  // The page said first that the attempt was ended for the candidate.
  const { mayClose, toldLater } = ATTEMPT_STRINGS.en;
  await expect(page.getByRole("status")).toHaveText(
    [allSaved(over), toldLater, mayClose].join(" "),
  );
  await page.reload();
  await expectPage(page, ENGLISH.entry.title);
});
