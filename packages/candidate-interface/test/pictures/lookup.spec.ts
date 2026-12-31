/** What the lookup page of score reports does with a number typed into it. */
import { expect, test } from "@playwright/test";
import { reach } from "@provatia/platform-testing/screen-check";
import { refusal } from "@provatia/platform-testing/stand-in";

import { NOT_FOUND_STRINGS } from "../../src/locales/not-found.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { PAGES } from "../page.ts";
import { addressOfReport, NOT_KEPT } from "./signed-report.ts";
import { answerWith, OUTCOMES, REPORT } from "./stand-in.ts";

/**
 * platform/score-reports#Lookup page without a number
 * platform/score-reports#Lookup read by a screen reader
 * platform/score-reports#Number typed in lower case
 * platform/score-reports#Number of no report
 */
test("the lookup page asks for a number, shows with the keyboard alone whether the report of one typed in lower case and hyphens is issued and then its values, and nothing of it for a number of no report", async ({
  page,
}) => {
  const words = REPORT_STRINGS.en;
  await answerWith(page, {
    [`GET /v1/reports/${REPORT.number}`]: REPORT,
    "GET /v1/reports/AAAAAAAAAAAAAAAA": refusal(404, "not_found"),
  });
  const field = page.getByLabel(words.number);
  const description = page.locator("#description");
  const state = page.locator("#report [role=status]");
  const lookUp = async (typed: string) => {
    await reach(page, field);
    await page.keyboard.press("ControlOrMeta+A");
    await page.keyboard.type(typed);
    await page.keyboard.press("Enter");
  };
  for (const [address, held] of [
    [`${PAGES}report.html`, ""],
    ["/reports/7K3M%ZZ", "7K3M ZZ"],
    ["/reports/", ""],
  ] as const) {
    await page.goto(address);
    await expect(field).toHaveValue(held);
  }
  await expect(description).toHaveText(words.lookUp.description);
  // Check pressed with no number asks for one, and looks nothing up.
  await page.getByRole("button", { name: words.lookUp.check }).press("Enter");
  await expect(description).toHaveText(words.lookUp.empty);
  await expect(field).toHaveAttribute("aria-invalid", "true");

  await lookUp("7k3m-9qx2-t4hw-8rnc");
  await expect(state).toHaveText(words.lookUp.isIssued);
  await expect(page.locator("#report dt")).toHaveText([
    words.organization,
    words.examination,
    words.name,
    words.entryNumber,
    words.completed,
    ...OUTCOMES.map(({ label = "" }) => label),
  ]);

  await lookUp("AAAA-AAAA-AAAA-AAAA");
  await expect(description).toHaveText(NOT_FOUND_STRINGS.en.unknown);
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(state).toHaveText("");
  await expect(page.locator("#report dl")).toHaveCount(0);
});

for (const [language, said] of [
  ["en", /may be genuine and no longer kept: ask the organisation/],
  ["id", /mungkin asli dan tidak disimpan lagi: tanyakan kepada organisasi/],
] as const) {
  test.describe(`in a browser set to ${language}`, () => {
    test.use({ locale: language });

    /** platform/score-reports#Report of a deleted examination */
    test("the page of a report whose examination is deleted says that it may be genuine, and whom to ask", async ({
      page,
    }) => {
      await answerWith(page, {
        [`GET /v1/reports/${REPORT.number}`]: refusal(404, "not_found"),
      });
      await page.goto(`/reports/${REPORT.number}`);
      await expect(page.locator("#description")).toHaveText(said);
    });
  });
}

/**
 * platform/score-reports#Genuine report of a deleted examination
 * platform/score-reports#Requests of the lookup page
 */
test("the QR code of a report whose examination is deleted shows what the organisation signed, of which no request holds anything", async ({
  page,
}) => {
  await answerWith(page, {
    ...NOT_KEPT,
    "GET /v1/reports/AAAAAAAAAAAAAAAA": refusal(404, "not_found"),
  });
  const sent: string[] = [];
  page.on("request", (request) => {
    sent.push(`${request.url()} ${request.postData() ?? ""}`);
  });
  const address = addressOfReport();
  await page.goto(address);
  const state = page.locator("#report [role=status]");
  await expect(state).toContainText("the organisation below signed one");
  await expect(state).toContainText("withdrawn or replaced before that");
  await expect(page.locator("#report dd")).toContainText([
    REPORT.organization_name,
    REPORT.examination_title,
    REPORT.name,
    String(REPORT.entry_number),
  ]);
  const asked = sent.filter((request) => request.includes("/v1/"));
  expect(asked).toHaveLength(2);
  const [, statement = ""] = address.split("#");
  for (const held of [REPORT.name, ...statement.split(".")]) {
    expect(asked.filter((request) => request.includes(held))).toEqual([]);
  }

  // The number typed anew is another's, of which the code says nothing.
  await page.getByLabel(REPORT_STRINGS.en.number).fill("AAAAAAAAAAAAAAAA");
  await page.keyboard.press("Enter");
  await expect(page.locator("#description")).toHaveText(
    NOT_FOUND_STRINGS.en.unknown,
  );
  await expect(state).toHaveText("");
  await expect(page.locator("#report dl")).toHaveCount(0);
});

test.describe("in a browser set to French", () => {
  test.use({ locale: "fr-FR" });

  /** platform/score-reports#Lookup in a browser set to French */
  test("the lookup page is English, and asks the browser to offer no translation", async ({
    page,
  }) => {
    await answerWith(page, {});
    await page.goto("/reports/");
    await expect(page.locator("#description")).toHaveText(
      REPORT_STRINGS.en.lookUp.description,
    );
    await expect(page.locator('meta[name="google"]')).toHaveAttribute(
      "content",
      "notranslate",
    );
  });
});
