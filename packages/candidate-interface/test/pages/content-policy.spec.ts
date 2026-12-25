import { expect, type Page } from "@playwright/test";
import {
  expectFrameKept,
  expectNoFrameOf,
  expectScriptBlocked,
} from "@provatia/browser-testing/another-origin";
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import { answerPortable } from "@provatia/platform-testing/portable-answer";

import {
  admitEvery,
  CANDIDATE_NAME,
  enterCode,
  pressStart,
  publishedExamination,
  test,
} from "./support.ts";

/** platform/candidate-interface#Candidate page in a frame */
test("a page of another origin cannot show the entry page in a frame", async ({
  page,
  baseURL,
}) => {
  await expectNoFrameOf(
    page,
    `${baseURL ?? ""}/candidate/`,
    "provatia-candidate",
  );
});

test("a script of another origin the entry page is made to load is blocked", async ({
  page,
}) => {
  await page.goto("/candidate/");
  await expect(page.locator("provatia-candidate")).toBeVisible();
  await expectScriptBlocked(page);
});

/**
 * Starts in `page` an attempt of an examination whose question is a portable
 * custom interaction.
 */
async function startPortable(page: Page): Promise<void> {
  const archive = packageArchive(
    new URL("../../../../content/portable/", import.meta.url),
  );
  const examination = await publishedExamination("nothing", {
    archive,
    test: "portable-moons",
  });
  await enterCode(page, examination.accessCode);
  await expect(page.getByRole("heading", { level: 1 })).toContainText(
    CANDIDATE_NAME,
  );
  await admitEvery(examination);
  await pressStart(page);
}

/** platform/candidate-interface#Portable custom interaction in an examination */
test("a portable custom interaction runs in an examination, and the kernel records its response", async ({
  page,
}) => {
  await startPortable(page);
  await answerPortable(page);
});

/** player/portable-custom-interactions#Frame sent to another site */
test("a portable custom interaction that sends its frame to another site reaches nothing there", async ({
  page,
}) => {
  await expectFrameKept(page, () => startPortable(page), "Answer");
});
