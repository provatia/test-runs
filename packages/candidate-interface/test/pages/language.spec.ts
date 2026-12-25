import { expect } from "@playwright/test";
import { stringsOutsideLocale } from "@provatia/platform-testing/screen-check";
import { INDONESIAN as PLAYER_INDONESIAN } from "@provatia/player-components/locales";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import {
  admitEvery,
  CANDIDATE_NAME,
  enterCode,
  move,
  ORGANIZATION,
  PAGES,
  pressStart,
  publishedExamination,
  refuse,
  test,
} from "./support.ts";

/** A PNP document that asks for an interface in Javanese, then Indonesian. */
const PNP =
  '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><language-of-interface xml:lang="jv"/><language-of-interface xml:lang="id"/></access-for-all-pnp>';

/** What the first item of the examination package and its test show. */
const CONTENT = [
  "Mars examination",
  "Moons of Mars",
  "Moons",
  "How many moons does Mars have?",
  "One",
  "Two",
  "Three",
  /^(\d+\.)?\d{1,2}\.\d{2}$/,
];

/** platform/candidate-interface#PNP document over the browser */
test("a candidate whose PNP document asks for Indonesian waits and takes the examination in Indonesian, in a browser that prefers English", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    pnpDocument: PNP,
  });
  await page.goto(PAGES);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await enterCode(page, examination.accessCode);

  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(
    INDONESIAN.strings.waiting.heading(CANDIDATE_NAME),
  );
  await expect(page.locator("html")).toHaveAttribute("lang", "id");
  expect(
    await stringsOutsideLocale(page, INDONESIAN.strings, [
      CANDIDATE_NAME,
      examination.reference,
      examination.title,
      ORGANIZATION,
    ]),
  ).toEqual([]);
  // platform/candidate-interface#Title in a language not stated
  await expect(
    page.getByText(examination.title, { exact: true }),
  ).toHaveAttribute("lang", "");

  await admitEvery(examination);
  await expect(heading).toHaveText(
    INDONESIAN.strings.start.heading(CANDIDATE_NAME),
  );
  expect(
    await stringsOutsideLocale(page, INDONESIAN.strings, [
      CANDIDATE_NAME,
      examination.reference,
      examination.title,
      ORGANIZATION,
    ]),
  ).toEqual([]);
  await expect(
    page.getByText(examination.title, { exact: true }),
  ).toHaveAttribute("lang", "");
  await pressStart(page, INDONESIAN);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(
    page.getByRole("button", {
      name: PLAYER_INDONESIAN.strings.navigation.next,
    }),
  ).toBeVisible();
  expect(
    await stringsOutsideLocale(
      page,
      { pages: INDONESIAN.strings, player: PLAYER_INDONESIAN.strings },
      CONTENT,
    ),
  ).toEqual([]);

  // A reload reads the language with the entry again.
  await page.reload();
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "id");
});

/** platform/candidate-interface#Candidate who reads Indonesian in a browser that prefers English */
test("a candidate who chooses Indonesian on the waiting page reads the pages in it, after a reload too, the focus staying on the choice", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await enterCode(page, examination.accessCode);
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(
    ENGLISH.strings.waiting.heading(CANDIDATE_NAME),
  );
  const choice = page.getByRole("combobox", {
    name: ENGLISH.strings.language,
  });
  // As a keyboard reaches it; Playwright chooses without focusing.
  await choice.focus();
  await choice.selectOption("id");

  await expect(heading).toHaveText(
    INDONESIAN.strings.waiting.heading(CANDIDATE_NAME),
  );
  await expect(page.locator("html")).toHaveAttribute("lang", "id");
  await expect(
    page.getByRole("combobox", { name: INDONESIAN.strings.language }),
  ).toBeFocused();
  expect(
    await stringsOutsideLocale(page, INDONESIAN.strings, [
      CANDIDATE_NAME,
      examination.reference,
      examination.title,
      ORGANIZATION,
    ]),
  ).toEqual([]);
  await page.reload();
  await expect(heading).toHaveText(
    INDONESIAN.strings.waiting.heading(CANDIDATE_NAME),
  );
  await expect(page.locator("html")).toHaveAttribute("lang", "id");
});

/** platform/candidate-interface#Language chosen before the access code */
test("a candidate who chooses Indonesian on the entry page keeps what they typed, and reads every page after it in Indonesian, the score board and the lookup page included", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await page.goto(PAGES);
  const field = page.getByLabel(ENGLISH.strings.entry.accessCode);
  await field.fill(examination.accessCode.slice(0, 4));
  const choice = page.getByRole("combobox");
  await choice.focus();
  await choice.selectOption("id");

  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(INDONESIAN.strings.entry.title);
  await expect(choice).toBeFocused();
  const typed = page.getByLabel(INDONESIAN.strings.entry.accessCode);
  await expect(typed).toHaveValue(examination.accessCode.slice(0, 4));
  await typed.fill(examination.accessCode);
  await expect(heading).toHaveText(
    INDONESIAN.strings.waiting.heading(CANDIDATE_NAME),
  );

  await page.goto(`${PAGES}board.html#exm_none`);
  await expect(heading).toHaveText(BOARD_STRINGS.id.gone.title);
  await page.goto("/reports/");
  await expect(heading).toHaveText(REPORT_STRINGS.id.lookUp.title);
  await choice.selectOption("en");
  await expect(heading).toHaveText(REPORT_STRINGS.en.lookUp.title);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test("a language chosen while the page after the access code loads is that of the page, which is shown", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await page.goto(PAGES);
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(ENGLISH.strings.entry.title);
  const loaded = Promise.withResolvers<undefined>();
  // The strings of the pages after the code; what decides which comes first.
  const strings = "**/assets/english-*.js";
  await page.route(strings, async (route) => {
    await loaded.promise;
    await route.continue();
  });
  const asked = page.waitForRequest(strings);
  const entered = page.waitForResponse("**/v1/entry");
  await page
    .getByLabel(ENGLISH.strings.entry.accessCode)
    .fill(examination.accessCode);
  await asked;
  await (await entered).finished();
  // The page reads the answer, and asks for the next page.
  await page.evaluate(() => new Promise((resolve) => setTimeout(resolve, 100)));
  await page.getByRole("combobox").selectOption("id");
  loaded.resolve(undefined);

  await expect(heading).toHaveText(
    INDONESIAN.strings.waiting.heading(CANDIDATE_NAME),
  );
});

for (const [language, locale, differences] of [
  ["English", ENGLISH, {}],
  ["Indonesian", INDONESIAN, { pnpDocument: PNP }],
] as const) {
  /** platform/candidate-interface#Refused while the page asks nothing */
  test(`a candidate who reads ${language} and is refused while their page asks nothing is told so in ${language} once it asks again, without their name`, async ({
    page,
  }) => {
    const examination = await publishedExamination("nothing", differences);
    await enterCode(page, examination.accessCode);
    const heading = page.getByRole("heading", { level: 1 });
    await expect(heading).toHaveText(
      locale.strings.waiting.heading(CANDIDATE_NAME),
    );
    // The tab keeps its entry token, and asks nothing until it is back.
    await page.goto("about:blank");
    await refuse(examination);
    await page.goto(PAGES);

    await expect(heading).toHaveText(locale.strings.refused.title);
    await expect(page.locator("html")).toHaveAttribute("lang", locale.language);
    expect(
      await stringsOutsideLocale(page, locale.strings, [ORGANIZATION]),
    ).toEqual([]);
  });

  /** platform/candidate-interface#Moved to another examination during the attempt */
  test(`a candidate who reads ${language} and whose entry is moved during the attempt is told in ${language} that the examination is over`, async ({
    page,
  }) => {
    const examination = await publishedExamination("nothing", differences);
    const makeUp = await publishedExamination("nothing");
    await enterCode(page, examination.accessCode);
    const heading = page.getByRole("heading", { level: 1 });
    await expect(heading).toHaveText(
      locale.strings.waiting.heading(CANDIDATE_NAME),
    );
    await admitEvery(examination);
    await pressStart(page, locale);
    await expect(page.locator("provatia-item [part=body]")).toBeVisible();
    await page.goto("about:blank");
    await move(examination, makeUp);
    await page.goto(PAGES);

    await expect(heading).toHaveText(locale.strings.end.over);
    await expect(page.getByText(locale.strings.end.savedKept)).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("lang", locale.language);
    expect(
      await stringsOutsideLocale(page, locale.strings, [ORGANIZATION]),
    ).toEqual([]);
  });
}

test("the entry page a refused candidate goes back to is in the language of the browser", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    pnpDocument: PNP,
  });
  await enterCode(page, examination.accessCode);
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(
    INDONESIAN.strings.waiting.heading(CANDIDATE_NAME),
  );

  await refuse(examination);
  await expect(heading).toHaveText(INDONESIAN.strings.refused.title);
  await page.getByRole("button", { name: INDONESIAN.strings.toEntry }).click();

  await expect(heading).toHaveText(ENGLISH.strings.entry.title);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test.describe("in a browser that prefers Indonesian", () => {
  test.use({ locale: "id-ID" });

  /** platform/candidate-interface#Before the access code */
  test("the entry page is shown in Indonesian", async ({ page }) => {
    await page.goto(PAGES);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(
      INDONESIAN.strings.entry.title,
    );
    await expect(page.locator("html")).toHaveAttribute("lang", "id");
    expect(await stringsOutsideLocale(page, INDONESIAN.strings)).toEqual([]);
  });
});
