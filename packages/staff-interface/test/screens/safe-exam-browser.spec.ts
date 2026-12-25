import { expect } from "@playwright/test";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  enrolledMember,
  importMarkedPackage,
  publishedExamination,
  signInAs,
  administratorTest as test,
} from "./support.ts";

/** The identifier of a published examination taken in Safe Exam Browser. */
async function inSafeExamBrowser(): Promise<string> {
  const { id } = await publishedExamination(await importMarkedPackage(), 1, {
    admitted_by: "invigilator",
    safe_exam_browser: true,
    browser_exam_keys: ["a".repeat(64)],
  });
  return id;
}

test("the settings of an examination taken in Safe Exam Browser save its configuration", async ({
  page,
}) => {
  const id = await inSafeExamBrowser();
  await page.goto(`/examinations/${id}/settings`);

  const download = page.waitForEvent("download");
  await page
    .getByRole("button", { name: EXAMINATIONS.examinations.saveConfiguration })
    .click();
  expect((await download).suggestedFilename()).toBe("examination.seb");
});

/** platform/staff-interface/examinations#Password read on the invigilation screen */
test("an invigilator reads the quit password on the invigilation screen once they ask for it", async ({
  page,
  baseURL,
}) => {
  const id = await inSafeExamBrowser();
  await signInAs(page, baseURL ?? "", await enrolledMember("invigilator"));
  const words = EXAMINATIONS.quitPassword;
  const path = `/v1/examinations/${id}/safe-exam-browser-quit-password`;
  let asked = 0;
  page.on("request", (request) => {
    asked += new URL(request.url()).pathname === path ? 1 : 0;
  });
  await page.goto(`/examinations/${id}/invigilation`);

  const section = page.getByRole("region", { name: words.title });
  await expect(section.getByText(words.description)).toBeVisible();
  expect(asked).toBe(0);
  await section.getByRole("button", { name: words.show }).click();

  await expect(section.getByRole("status")).toHaveText(
    /^[0-9a-z]{4}-[0-9a-z]{4}-[0-9a-z]{4}$/u,
  );
  expect(asked).toBe(1);
});
