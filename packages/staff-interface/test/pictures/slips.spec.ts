/** The slips of access codes as they are printed. */
import { expect, test } from "@playwright/test";
import { answerWith } from "@provatia/platform-testing/stand-in";

import { ALL_ENGLISH } from "../strings.ts";
import {
  CODES,
  fileAt,
  NOW,
  OPEN,
  ORGANIZATION,
  page as pageOf,
} from "./stand-in.ts";

const GROUPS = [
  "XI IPA 1",
  "Olimpiade Matematika Kabupaten",
  "Bimbingan Intensif UTBK",
];

/** A photo of three by four. */
const PHOTO = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="30" height="40"/>',
);

/** platform/staff-interface/examinations#Slip with a photo and several groups */
test("the QR code of a slip keeps its size under a photo and beside several groups", async ({
  page,
}) => {
  await page.clock.setFixedTime(NOW);
  const [first] = CODES;
  if (first === undefined) {
    throw new Error("the examination has codes");
  }
  const { entry } = first;
  const at = `/examinations/${OPEN.id}`;
  await answerWith(page, fileAt, {
    ...ORGANIZATION,
    [`GET /v1${at}/access-codes`]: pageOf([
      { ...first, groups: GROUPS, has_photo: true },
    ]),
  });
  await page.route(`**/v1${at}/entries/${entry}/photo`, (route) =>
    route.fulfill({ contentType: "image/svg+xml", body: PHOTO }),
  );
  await page.addInitScript(() => {
    window.print = () => {
      document.documentElement.setAttribute("data-printed", "");
    };
  });
  await page.goto(`${at}/access-codes`);
  await page
    .getByRole("button", { name: ALL_ENGLISH.examinations.print, exact: true })
    .click();
  await page.locator("html[data-printed]").waitFor();
  // As wide as A4 is between the margins that browsers give it.
  await page.setViewportSize({ width: 718, height: 1000 });
  await page.emulateMedia({ media: "print" });

  const slip = page.locator(".staff-slips li");
  const [photo, code, text] = await slip.evaluate((shown) =>
    ["img", "img:last-child", "div"].map((part) => {
      const { left, top, right, bottom } =
        shown.querySelector(part)?.getBoundingClientRect() ?? new DOMRect();
      return { left, top, right, bottom, width: right - left };
    }),
  );
  expect([photo?.width, code?.width]).toEqual([96, 96]);
  expect(photo?.bottom).toBeLessThanOrEqual(code?.top ?? 0);
  expect(text?.left).toBeGreaterThan(code?.right ?? 0);
  await expect(slip.locator("div")).toContainText(GROUPS.join(", "));
});
