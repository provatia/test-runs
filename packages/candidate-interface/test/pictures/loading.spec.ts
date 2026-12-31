/** What the candidate pages load, and when, and what they say where it fails. */
import { readdirSync, readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { expectPage, PAGES, tellHidden } from "../page.ts";
import {
  ADMITTED,
  admitted,
  answerWith,
  BUILD,
  entered,
  OPEN_ATTEMPT,
  REFUSED,
  REPORT,
  WAITING,
} from "./stand-in.ts";
import { WITH_CODE } from "./states.ts";

/** The scripts of the build that hold `text`, by the path of each. */
function scriptsWith(text: RegExp): string[] {
  const assets = new URL("assets/", BUILD);
  return readdirSync(assets)
    .filter((name) => name.endsWith(".js"))
    .filter((name) => text.test(readFileSync(new URL(name, assets), "utf8")))
    .map((name) => `${PAGES}assets/${name}`);
}

/** The script that defines the player, which the pages name and do not hold. */
const [PLAYER = ""] = scriptsWith(
  /customElements\.define\(["'`]provatia-player["'`]/,
);

/** The scripts `page` asks for from now on, by their paths. */
function scriptsAsked(page: Page): string[] {
  const asked: string[] = [];
  page.on("request", (request) => {
    const { pathname } = new URL(request.url());
    if (pathname.endsWith(".js")) {
      asked.push(pathname);
    }
  });
  return asked;
}

/** Has the scripts whose path `isAway` tells answered with status 502. */
async function withoutScripts(
  page: Page,
  isAway: (path: string) => boolean,
): Promise<void> {
  await page.route("**/assets/*.js", (route, request) =>
    isAway(new URL(request.url()).pathname)
      ? route.fulfill({ status: 502 })
      : route.fallback(),
  );
}

/** platform/candidate-interface#Files missing for a while */
test("a page whose later files do not load says so, and goes on by itself once they do", async ({
  page,
}) => {
  await page.clock.install();
  const asked = scriptsAsked(page);
  await answerWith(page, {
    "POST /v1/entry": entered(WAITING),
    "GET /v1/entry": WAITING,
  });
  await page.goto(PAGES);
  await expectPage(page, ENGLISH.entry.title);
  const first = new Set(asked);
  let isAway = true;
  await withoutScripts(page, (path) => isAway && !first.has(path));
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.unanswered.title);
  const missed = asked.length;
  await page.clock.runFor(30_000);
  await expect.poll(() => asked.length).toBeGreaterThan(missed);
  await expectPage(page, ENGLISH.unanswered.title);

  isAway = false;
  await page.clock.runFor(30_000);
  await expectPage(page, ENGLISH.waiting.heading(WAITING.name));
});

/** platform/candidate-interface#Files missing for a while */
test("a page whose device check does not load goes on by itself once it does", async ({
  page,
}) => {
  await page.clock.install();
  await answerWith(page, admitted({ device_check: "sound" }));
  let isAway = true;
  await withoutScripts(
    page,
    (path) => isAway && path.includes("/device-check-"),
  );
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.unanswered.title);
  isAway = false;
  await page.clock.runFor(30_000);
  await expectPage(page, ENGLISH.start.heading(ADMITTED.name));
  await expect(page.locator("provatia-device-check")).toHaveCount(1);
});

/**
 * The time of the attempt runs while its page is missing.
 *
 * platform/candidate-interface#Files missing for a while
 */
test("an open attempt whose language's file does not load opens by itself once it does", async ({
  page,
}) => {
  await page.clock.install();
  await answerWith(page, {
    ...OPEN_ATTEMPT,
    "POST /v1/entry": entered({
      ...ADMITTED,
      attempt_open: true,
      interface_languages: ["id"],
    }),
  });
  let isAway = true;
  await withoutScripts(page, (path) => isAway && path.includes("/indonesian-"));
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.unanswered.title);
  isAway = false;
  await page.clock.runFor(30_000);
  await expect(page.locator("provatia-player")).toHaveCount(1);
});

/** platform/candidate-interface#Entry page without the player */
test("the entry page downloads no code of the player, which loads while the candidate waits", async ({
  page,
}) => {
  const asked = scriptsAsked(page);
  await answerWith(page, { "POST /v1/entry": entered(WAITING) });
  await page.goto(PAGES);
  await expectPage(page, ENGLISH.entry.title);
  expect(asked.length).toBeGreaterThan(0);
  expect(asked).not.toContain(PLAYER);

  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.waiting.heading(WAITING.name));
  await expect.poll(() => asked).toContain(PLAYER);
});

/** platform/candidate-interface#Player that does not load */
test("code that does not load is said so and starts no attempt, and Try again shows the page it was for", async ({
  page,
}) => {
  const started: string[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/v1/entry/attempts")) {
      started.push(request.method());
    }
  });
  await answerWith(page, {
    ...admitted(),
    ...OPEN_ATTEMPT,
    "GET /v1/entry": ADMITTED,
  });
  const start = page.getByRole("button", { name: ENGLISH.start.start });
  const retry = page.getByRole("button", { name: ENGLISH.entry.retry });
  const missing = async (script: string) => {
    await page.route(script, (route) => route.abort());
    return () => page.unroute(script);
  };

  const loadPages = await missing("**/assets/drawing-*.js");
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.unanswered.title);
  await loadPages();
  const loadPlayer = await missing(`**${PLAYER}`);
  await retry.click();
  await start.click();
  await expectPage(page, ENGLISH.unanswered.title);
  expect(started).toEqual([]);

  await loadPlayer();
  await retry.click();
  await start.click();
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
});

/** platform/candidate-interface#Page that takes long to load */
test("a page whose entry is not answered for says that it is loading", async ({
  page,
}) => {
  await answerWith(page, { "POST /v1/entry": entered(WAITING) });
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.waiting.heading(WAITING.name));
  await page.reload();
  await expect(page.getByText(ENGLISH.reading)).toHaveCSS("opacity", "1");
});

/** platform/candidate-interface#Page that takes long to load where less motion is asked for */
test("where less motion is asked for, a page says that it is loading after a second, and not before", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await answerWith(page, { "GET /v1/score-boards/exm_1": "never" });
  await page.goto(`${PAGES}board.html#exm_1`);
  const said = page.getByText(BOARD_STRINGS.en.reading);
  const shownAt = (milliseconds: number) =>
    said.evaluate((element, at) => {
      for (const animation of element.getAnimations()) {
        animation.pause();
        animation.currentTime = at;
      }
      return getComputedStyle(element).opacity;
    }, milliseconds);
  expect(await shownAt(1_000)).toBe("0");
  expect(await shownAt(1_200)).toBe("1");
});

/** platform/score-board#Board that takes long to load */
test("a score board that is not answered for yet says that it is loading, and nothing of the browser", async ({
  page,
}) => {
  await answerWith(page, { "GET /v1/score-boards/exm_1": "never" });
  await page.goto(`${PAGES}board.html#exm_1`);
  await expect(page.getByText(BOARD_STRINGS.en.reading)).toHaveCSS(
    "opacity",
    "1",
  );
  await expect(page.getByText("Safari 16.4").first()).toBeHidden();
});

/** platform/candidate-interface#Score board or report that is not answered for */
test("a score board and a lookup that are not answered for say so after 30 seconds", async ({
  page,
}) => {
  await answerWith(page, {
    "GET /v1/score-boards/exm_1": "never",
    [`GET /v1/reports/${REPORT.number}`]: "never",
  });
  await page.clock.install();
  for (const [address, said] of [
    [`${PAGES}board.html#exm_1`, BOARD_STRINGS.en.unavailable],
    [`/reports/${REPORT.number}`, REPORT_STRINGS.en.lookUp.unavailable],
  ] as const) {
    const asked = page.waitForRequest("**/v1/**");
    await page.goto(address);
    await asked;
    await page.clock.runFor(29_000);
    await expect(page.getByText(said)).toHaveCount(0);
    await page.clock.runFor(1_000);
    await expect(page.getByText(said)).toBeVisible();
  }
});

/** platform/candidate-interface#First computer loaded again */
test("a page loaded again after its attempt went on in another browser leaves nothing of the attempt on the device", async ({
  page,
}) => {
  await answerWith(page, {
    "GET /v1/entry": { ...REFUSED, ended: "replaced" },
  });
  await page.goto(PAGES);
  await page.evaluate(async () => {
    sessionStorage.setItem("provatia-entry-token", "ent_secret");
    localStorage.setItem("provatia-kept", "{}");
    await new Promise((resolve) => {
      indexedDB.open("provatia-saves").onsuccess = ({ target }) => {
        (target as IDBOpenDBRequest).result.close();
        resolve(undefined);
      };
    });
  });

  await page.reload();

  await expectPage(page, ENGLISH.elsewhere.title);
  await expect
    .poll(() =>
      page.evaluate(async () => ({
        flags: localStorage.getItem("provatia-kept"),
        answers: (await indexedDB.databases()).filter(
          ({ name }) => name === "provatia-saves",
        ),
      })),
    )
    .toEqual({ flags: null, answers: [] });
  await page.getByRole("button", { name: ENGLISH.toEntry }).click();
  await expectPage(page, ENGLISH.entry.title);
});

/** platform/candidate-interface#Duplicate loaded behind the tab */
test("a duplicate that loads behind the tab asks for the attempt once it is shown, and not before", async ({
  page,
}) => {
  const asked: string[] = [];
  page.on("request", (request) => {
    const { pathname } = new URL(request.url());
    if (pathname.startsWith("/v1/entry")) {
      asked.push(`${request.method()} ${pathname}`);
    }
  });
  await answerWith(page, {
    ...OPEN_ATTEMPT,
    "GET /v1/entry": { ...ADMITTED, attempt_open: true },
  });
  await page.addInitScript(() => {
    sessionStorage.setItem("provatia-entry-token", "ent_secret");
  });
  await page.addInitScript(tellHidden, true);
  await page.goto(PAGES);
  await page.waitForLoadState("networkidle");
  expect(asked).toEqual(["GET /v1/entry"]);

  await page.evaluate(tellHidden, false);

  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  expect(asked).toEqual([
    "GET /v1/entry",
    "POST /v1/entry/candidate-session-tokens",
  ]);
});

/** platform/candidate-interface#Code entered in a second tab during an attempt */
test("a tab whose attempt goes on in another tab of the browser leaves what the device holds of it", async ({
  page,
  context,
}) => {
  await answerWith(page, {
    "GET /v1/entry": { ...REFUSED, ended: "replaced" },
  });
  await page.goto(PAGES);
  const flags = () =>
    page.evaluate(() => localStorage.getItem("provatia-kept"));
  const loadAgain = async () => {
    await page.evaluate(() => {
      sessionStorage.setItem("provatia-entry-token", "ent_secret");
      localStorage.setItem("provatia-kept", "{}");
    });
    await page.reload();
    await expectPage(page, ENGLISH.elsewhere.title);
  };
  const second = await context.newPage();
  await answerWith(second, { "POST /v1/entry": entered(WAITING) });
  await second.goto(WITH_CODE);
  await expect(second.getByText(ENGLISH.waiting.explanation)).toBeVisible();

  await loadAgain();
  await page.waitForLoadState("networkidle");
  expect(await flags()).toBe("{}");

  await second.close();
  await loadAgain();
  await expect.poll(flags).toBeNull();
});
