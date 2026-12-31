import { expect, type Page, type Route } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import type {
  CandidateRecord,
  InvitedStaffMember,
  IssuedCredential,
  ListedContent,
  ResultsOfEntry,
  Test,
} from "@provatia/platform-client";
import { enter, ESSAY } from "@provatia/platform-testing/candidates";
import {
  stringsOutsideLocale,
  wcagFailures,
} from "@provatia/platform-testing/screen-check";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  SCREEN_PATHS,
  screenAt,
  type ScreenPath,
} from "../../src/navigation/paths.ts";
import {
  DATA,
  DISPLAY_NAME,
  enrolledMember,
  groupMarked,
  importMarkedPackage,
  languageNames,
  LANGUAGES,
  markEssay,
  type PageOf,
  publishedExamination,
  signInAs,
  sitExamination,
  takeEssay,
  templateTexts,
  administratorTest as test,
  uniqueEmailAddress,
} from "./support.ts";

/**
 * A window that shows each screen whole. In a lower one the foot of the player
 * lies over what the reader has yet to scroll to, whose contrast the check
 * cannot tell.
 */
const WHOLE = { width: 1280, height: 1440 };

/** The time zone of the browser. */
const TIME_ZONE = "Asia/Jakarta";

/** The test template whose screens are opened, and a section with places. */
const TEMPLATE = "academic-english-in-stages";
const SECTION = "LISTENING1";

/** The room of the examination, which has hours of its own. */
const ROOM = "Lab 2";

/**
 * A value for each parameter of the paths, by its name, made through the
 * API: an examination in progress with one entry that waits, one whose
 * essay is marked, and one whose essay is taken to mark, and one of each
 * other resource.
 */
async function parameters(
  publicUrl: string,
): Promise<Readonly<Record<string, string>>> {
  const mark = await importMarkedPackage();
  const { data: items } = await asStaff<PageOf<ListedContent>>(
    "GET",
    `/v1/content?kind=item&title=${mark}%20Moons`,
  );
  const assembled = await asStaff<Test>("POST", "/v1/tests", {
    title: `${mark} assembled`,
    navigation_mode: "nonlinear",
    parts: [
      {
        title: "Mars",
        sections: [{ title: "Moons", items: [{ item: items[0]?.id }] }],
      },
    ],
  });
  const hours = {
    opens_at: new Date(Date.now() - 300_000).toISOString(),
    closes_at: new Date(Date.now() + 3_600_000).toISOString(),
  };
  const { id, candidates, codes } = await publishedExamination(mark, 3, {
    rooms: [{ name: ROOM, ...hours }],
  });
  const group = await groupMarked(mark, candidates.slice(0, 1));
  await sitExamination(publicUrl, id, codes[0], ESSAY);
  const scored = await markEssay(id);
  await sitExamination(publicUrl, id, codes[1], ESSAY);
  const open = await takeEssay(id);
  await enter(publicUrl, codes[2]?.access_code ?? "");
  const { data: results } = await asStaff<PageOf<ResultsOfEntry>>(
    "GET",
    `/v1/examinations/${id}/results`,
  );
  const { staff_member: member } = await asStaff<InvitedStaffMember>(
    "POST",
    "/v1/staff-members",
    {
      display_name: `Citra Lestari ${mark}`,
      email_address: uniqueEmailAddress(),
      roles: ["marker"],
    },
  );
  const { platform_credential: credential } = await asStaff<IssuedCredential>(
    "POST",
    "/v1/platform-credentials",
    { name: `Audited ${mark}`, scopes: ["events:read"] },
  );
  const record: CandidateRecord | undefined = candidates[0];
  return {
    content: assembled.id,
    version: "1",
    group: group.id,
    record: record?.id ?? "",
    examination: id,
    entry: codes[2]?.entry ?? "",
    room: ROOM,
    item: "ESSAY",
    taken: open,
    attempt:
      results.find(({ reference }) => reference === record?.reference)
        ?.attempts[0]?.attempt ?? "",
    scored,
    template: TEMPLATE,
    section: SECTION,
    member: member.id,
    credential: credential.id,
  };
}

/**
 * The titles of the content the first page of a list of the item bank
 * shows, which the other tests of the suite import while this one runs.
 */
async function titles(): Promise<readonly string[]> {
  const pages = await Promise.all(
    ["", "?kind=item"].map((query) =>
      asStaff<PageOf<ListedContent>>("GET", `/v1/content${query}`),
    ),
  );
  return pages.flatMap(({ data }) => data.map(({ title }) => title));
}

/**
 * The address of the screen of `path`, with `values` for its parameters;
 * throws for a parameter without one, as of a screen that is new.
 */
function addressOf(
  path: string,
  values: Readonly<Record<string, string>>,
): string {
  return path.replace(/:(\w+)/g, (_, name: string) => {
    const value = values[name];
    if (value === undefined || value === "") {
      throw new Error(
        `the path ${path} has a parameter this test makes no value of, ${name}`,
      );
    }
    return encodeURIComponent(value);
  });
}

/** Resolves once `page` has asked for nothing for a while. */
async function settled(page: Page): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  // A player waits for a change of its attempt for as long as it is shown.
  await page
    .waitForLoadState("networkidle", { timeout: 5_000 })
    .catch(() => undefined);
}

/** What the test's data shows on one screen or another. */
const SHOWN = [
  ...Object.values(DATA),
  ROOM,
  DISPLAY_NAME,
  ESSAY.ESSAY.base.string,
  // What the items of the examination package ask, and how one is marked.
  "Why is Mars red?",
  "How many moons does Mars have?",
  /^(One|Two|Three)$/,
  "Give 5 for rust, or iron oxide, on the surface of Mars, 3 for iron or rust without where it lies, and 0 otherwise.",
  "Upload a drawing of the orbits of Phobos and Deimos, each with its name, that shows which moon is closer to Mars, as a PDF document or a PNG image.",
  "Moons",
  // The points of a new question.
  /^1$/,
  // The time spent on an item.
  /^(\d+ (min|mnt) )?\d+ (sec|dtk)$/,
];

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale, timezoneId: TIME_ZONE });

    /** platform/staff-interface/accessibility#Automated check of every screen */
    test("every screen the interface has a path of meets WCAG 2.2 level AA in each variant, needs no horizontal scrolling 320 pixels wide or enlarged four times, has no control over another, and shows no string of no locale", async ({
      page,
      baseURL,
    }) => {
      // Each of the screens is loaded and analysed three times.
      test.setTimeout(400_000);
      const values = await parameters(baseURL ?? "");
      const ofTemplates = await templateTexts(TEMPLATE);
      const failures: Record<string, unknown> = {};
      await page.setViewportSize(WHOLE);
      for (const path of SCREEN_PATHS) {
        // Another test may delete what it imported once the screen shows it.
        const before = await titles();
        await page.goto(addressOf(path, values));
        await settled(page);
        const heading = page.getByRole("heading", { level: 1 });
        const found = {
          // The screen itself, and not why there is none.
          notFound:
            (await heading.textContent()) === strings.shell.notFoundTitle,
          refusals: await page.getByRole("alert").allTextContents(),
          strings: await stringsOutsideLocale(page, strings, [
            ...SHOWN,
            ...ofTemplates,
            ...before,
            ...(await titles()),
            ...(await languageNames(page, strings)),
          ]),
          wcag: await wcagFailures(page),
          layout: await layoutFailures(page),
        };
        await page.setViewportSize({ width: 320, height: 640 });
        found.layout.push(...(await layoutFailures(page)));
        // A window of 1280 by 1024 pixels, enlarged four times.
        await page.setViewportSize({ width: 320, height: 256 });
        found.layout.push(...(await layoutFailures(page)));
        await page.setViewportSize(WHOLE);
        if (
          found.notFound ||
          found.refusals.length > 0 ||
          found.strings.length > 0 ||
          found.layout.length > 0 ||
          Object.keys(found.wcag).length > 0
        ) {
          failures[path] = found;
        }
      }
      expect(failures).toEqual({});
    });
  });
}

/** platform/staff-interface/navigation#Every address as every role */
for (const role of [
  "author",
  "invigilator",
  "coordinator",
  "marker",
  "results",
] as const) {
  test(`every address answers the ${role} role with its screen or that there is none, and no screen asks for or leads to what the role refuses`, async ({
    page,
    baseURL,
  }) => {
    const values = await parameters(baseURL ?? "");
    await signInAs(page, baseURL ?? "", await enrolledMember(role));
    const refused: string[] = [];
    page.on("response", (response) => {
      if (response.status() === 403) {
        refused.push(`${page.url()} ${response.url()}`);
      }
    });
    const missing = new Set<string>();
    const links: (readonly [ScreenPath, string])[] = [];
    for (const path of SCREEN_PATHS) {
      await page.goto(addressOf(path, values));
      await settled(page);
      const heading = page.getByRole("heading", { level: 1 });
      if ((await heading.textContent()) === ENGLISH.shell.notFoundTitle) {
        missing.add(path);
        await expect(
          page
            .getByRole("main")
            .getByRole("link", { name: ENGLISH.shell.toStart }),
          path,
        ).toHaveAttribute("href", "/");
        continue;
      }
      const targets = await page
        .getByRole("link")
        .evaluateAll((each) =>
          each.map((link) => link.getAttribute("href") ?? ""),
        );
      for (const target of targets) {
        const { pathname } = new URL(target, page.url());
        links.push([path, screenAt(pathname)?.screen ?? pathname]);
      }
    }
    expect(refused).toEqual([]);
    expect(missing.size).toBeGreaterThan(0);
    expect(missing.size).toBeLessThan(SCREEN_PATHS.length);
    expect(links.filter(([, target]) => missing.has(target))).toEqual([]);
  });
}

/**
 * The screens that read nothing of the API but the staff session: one's own
 * account, the index of the settings, and the forms that create.
 */
const UNREAD: ReadonlySet<ScreenPath> = new Set([
  "/account",
  "/examinations/new",
  "/item-bank/import",
  "/item-bank/new-test",
  "/item-bank/questions/new",
  "/item-bank/questions/new/preview",
  "/item-bank/questions/paste",
  "/item-bank/passages/new",
  "/item-bank/:content/revision/preview",
  "/candidates/new",
  "/candidates/import",
  "/settings",
  "/settings/staff-members/new",
  "/settings/staff-members/import",
  "/settings/platform-credentials/new",
]);

/**
 * The screens that follow who is writing, which say what holds of the
 * candidates in place of that there is no connection.
 */
const FOLLOWING: ReadonlySet<ScreenPath> = new Set([
  "/examinations/:examination/invigilation",
  "/examinations/:examination/invigilation/:entry",
]);

/** platform/staff-interface/loading#Slow or lost connection */
test("every screen whose data is slow says that it is loading, one that gets none offers to try again, and it then shows what it is of", async ({
  page,
  baseURL,
}) => {
  const values = await parameters(baseURL ?? "");
  const loading = page
    .getByRole("status")
    .filter({ hasText: ENGLISH.fetching });
  const retry = page.getByRole("button", { name: ENGLISH.retry });
  for (const path of SCREEN_PATHS.filter((each) => !UNREAD.has(each))) {
    const alert = page.getByRole("alert").filter({
      hasText: FOLLOWING.has(path)
        ? EXAMINATIONS.invigilation.isBehind
        : ENGLISH.unavailable,
    });
    // The staff session is read, and nothing that the screen is of.
    const held: Route[] = [];
    let isLost = false;
    await page.route(/\/v1\/(?!me$)/, async (route) => {
      if (isLost) {
        await route.abort();
      } else {
        held.push(route);
      }
    });
    await page.goto(addressOf(path, values));
    await expect.poll(() => held.length, path).toBeGreaterThan(0);
    await expect(loading.first(), path).toBeVisible();
    isLost = true;
    await Promise.all(held.map((route) => route.abort()));
    await expect(alert.first(), path).toBeVisible();
    await expect(loading, path).toHaveCount(0);
    await page.unrouteAll();
    await retry.first().press("Enter");
    await expect(retry, path).toHaveCount(0);
    await expect(alert, path).toHaveCount(0);
    await expect(page.getByRole("heading", { level: 1 }), path).toBeFocused();
  }
});
