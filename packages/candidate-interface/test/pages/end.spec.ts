import { expect, type Page } from "@playwright/test";
import { editedPackage } from "@provatia/platform-testing/packages";
import { endTest } from "@provatia/player-testing/end-test";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import {
  admitEvery,
  close,
  endIn,
  enterCode,
  expectPage,
  LABELS,
  pressStart,
  publishedExamination,
  sectionScores,
  startAttempt,
  terminate,
  test,
} from "./support.ts";

/**
 * How long a page may take to show the end of its attempt: the 10 seconds
 * within which a candidate's waiting request returns after a time limit
 * elapsed (`specs/kernel/candidate-session` "Waiting requests at a time
 * limit"), after the 5 seconds of the latest limit these tests set. The
 * pages showed it within 7.4 seconds in 3 runs of these tests on a laptop.
 */
const END_SHOWN_MILLISECONDS = 15_000;

/**
 * Expects `page` to show that the attempt came to the end `end`, with every
 * answer saved, what comes next, and no item.
 */
async function expectEnd(
  page: Page,
  end: "ended" | "over" | "terminated" | "timeElapsed",
): Promise<void> {
  const strings = ENGLISH.end;
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    strings.allSaved(strings[end]),
    { timeout: END_SHOWN_MILLISECONDS },
  );
  await expect(
    page.getByText(ATTEMPT_STRINGS.en.toldLater, { exact: true }),
  ).toBeVisible();
  await expect(page.locator("provatia-player")).toHaveCount(0);
}

/** Expects the tab of `page` to have forgotten its entry. */
async function expectForgotten(page: Page): Promise<void> {
  await page.reload();
  await expect(page.getByLabel(ENGLISH.entry.accessCode)).toBeVisible();
}

/** platform/candidate-interface#Result told by the institution */
test("an attempt its candidate ends is done with every answer saved, and a reload asks for the access code again", async ({
  page,
}) => {
  await startAttempt(page, await publishedExamination("nothing"));

  await endTest(page);

  await expectEnd(page, "ended");
  await expectForgotten(page);
});

/**
 * platform/candidate-interface#Score at the end
 * platform/candidate-interface#Result awaiting a mark
 */
test("an attempt whose result is released as it ends shows the outcomes under their labels on the end page, the total as awaiting its mark and one that holds no value not at all, which the same code shows again before the close", async ({
  page,
}) => {
  const examination = await publishedExamination("score", {
    archive: sectionScores(),
    resultsReleased: "at_completion",
  });
  await enterCode(page, examination.accessCode);
  await admitEvery(examination);
  await pressStart(page);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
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
    { timeout: 10_000 },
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

/** platform/candidate-interface#Attempt ended by the candidate */
test("a candidate who will read a result is told that the same code shows it", async ({
  page,
}) => {
  await startAttempt(page, await publishedExamination("score"));

  await endTest(page);

  await expect(
    page.getByText(
      /^Your result is here once released, .+ at the earliest\. Enter the same code\.$/,
    ),
  ).toBeVisible();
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
  await expect(page.getByText(ENGLISH.end.savedKept)).toBeVisible({
    timeout: END_SHOWN_MILLISECONDS,
  });
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    new RegExp(`^(${ENGLISH.end.terminated}|${ENGLISH.end.over})$`),
  );
});

test("an attempt whose time elapses says that the time is up", async ({
  page,
}) => {
  const mark = crypto.randomUUID();
  const archive = editedPackage("examination", [
    { path: "test.xml", from: 'max-time="5400"', to: 'max-time="3"' },
    { path: "test.xml", from: "examination-mars", to: `mars-${mark}` },
  ]);
  await startAttempt(page, await publishedExamination("nothing", { archive }));

  await expectEnd(page, "timeElapsed");
  await expectForgotten(page);
});

test("an attempt an invigilator terminates says that it was ended", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);

  await terminate(examination);

  await expectEnd(page, "terminated");
  await expectForgotten(page);
});

/** platform/candidate-interface#Attempt terminated by the close */
test("an attempt the close of the examination terminates says that the examination is over", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);

  await close(examination);

  await expectEnd(page, "over");
  // The page said first that the attempt was ended for the candidate.
  await expect(page.getByRole("status")).toHaveText(
    [
      ENGLISH.end.allSaved(ENGLISH.end.over),
      ATTEMPT_STRINGS.en.toldLater,
      ATTEMPT_STRINGS.en.mayClose,
    ].join(" "),
  );
  await expectForgotten(page);
});

/** platform/candidate-interface#Attempt ended at the examination's end */
test("an attempt the examination's end completes says that the examination is over", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);

  await endIn(examination, 5);

  await expectEnd(page, "over");
  await expectForgotten(page);
});
