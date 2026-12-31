import { type Browser, expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import {
  recordWaysOut,
  type WayOut,
  waysOutOf,
} from "@provatia/player-testing/ways-out";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  answer,
  endPart,
  newPage,
  option,
  place,
  publishExamination,
} from "../../steps/simulation.ts";
import { closeExamination, press, releaseOthers } from "../../steps/staff.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import { expectOptions } from "../steps/question-screen.ts";
import { resultLaterRun } from "../steps/results.ts";
import { type Runs, test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

/** The candidate of the examination taken in Safe Exam Browser. */
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The SHA-256 of `text`, in hexadecimal. */
function sha256(text: string): string {
  return createHash("sha256").update(text).digest("hex");
}

/** The Browser Exam Keys of two versions of Safe Exam Browser. */
const BROWSER_EXAM_KEYS = [sha256("version 1"), sha256("version 2")] as const;

/** The item of a page's session storage that has it lack the API below. */
const ORDINARY = "ordinary-browser";

/**
 * Gives `page` what Safe Exam Browser for macOS gives the page at `loaded`
 * through its JavaScript API, the hashes of the Config Key `configKey` and
 * the Browser Exam Key `browserExamKey`, unless the page holds `ORDINARY`.
 */
async function giveKeys(
  page: Page,
  loaded: string,
  configKey: string,
  browserExamKey: string,
): Promise<void> {
  await page.addInitScript(
    ({ ordinary, security }) => {
      if (sessionStorage.getItem(ordinary) === null) {
        Object.assign(globalThis, { SafeExamBrowser: { security } });
      }
    },
    {
      ordinary: ORDINARY,
      security: {
        configKey: sha256(`${loaded}${configKey}`),
        browserExamKey: sha256(`${loaded}${browserExamKey}`),
      },
    },
  );
}

/**
 * The runs of an examination of SIMAK UI taken in Safe Exam Browser and
 * admitted by an invigilator, each in an ordinary browser whose page is
 * given the keys as `giveKeys` says; no run is made in Safe Exam Browser
 * itself. A code entered without the keys is answered with the link that opens
 * Safe Exam Browser, whose configuration is the one staff save, and one entered
 * with a key the examination does not hold, with what is wrong. With the keys
 * the candidate enters, waits, starts, answers, is stopped once their page
 * lacks them, goes on once resumed, goes through the five subtests, and ends,
 * while every link, form, `target`, and window a page offers is recorded as it
 * is rendered.
 */
async function safeExamBrowserRuns(
  runs: Runs,
  browser: Browser,
  administrator: Page,
  examination: string,
): Promise<void> {
  const origin = new URL(administrator.url()).origin;
  const staff = async <T>(path: string, data?: object): Promise<T> => {
    const answer = await administrator.request.fetch(path, {
      method: data === undefined ? "GET" : "POST",
      headers: { Origin: origin },
      ...(data === undefined ? {} : { data }),
    });
    expect(answer.ok(), await answer.text()).toBe(true);
    return (await answer.json()) as T;
  };
  const held = await staff<{ test: string; test_version: number }>(
    `/v1/examinations/${examination}`,
  );
  const record = await staff<{ id: string }>("/v1/candidate-records", {
    name: BUDI.name,
    reference: BUDI.reference,
  });
  const created = await staff<{ id: string }>("/v1/examinations", {
    title: `SIMAK UI in Safe Exam Browser, ${MARK}`,
    test: held.test,
    test_version: held.test_version,
    opens_at: new Date(Date.now() - 60_000).toISOString(),
    closes_at: new Date(Date.now() + 10_800_000).toISOString(),
    attempt_limit: 1,
    safe_exam_browser: true,
  });
  await staff(`/v1/examinations/${created.id}/entries`, {
    candidate_records: [record.id],
  });
  // What each version of the browser computes its key from.
  const { browserExamKeys, saveConfiguration } = EXAMINATIONS.examinations;
  await administrator.goto(`/examinations/${created.id}/settings`);
  const download = administrator.waitForEvent("download");
  await press(administrator, saveConfiguration);
  const saved = readFileSync(await (await download).path());
  await administrator
    .getByRole("textbox", { name: browserExamKeys })
    .fill(BROWSER_EXAM_KEYS.join("\n"));
  await press(administrator, WORDS.save);
  await administrator.waitForURL(`**/examinations/${created.id}`);
  const published = await staff<{ config_key: string }>(
    `/v1/examinations/${created.id}/publication`,
    {},
  );
  const codes = await staff<{ data: { access_code: string }[] }>(
    `/v1/examinations/${created.id}/access-codes`,
  );
  const loaded = `${origin}/candidate/`;
  const code = codes.data[0]?.access_code ?? "";
  const configKey = published.config_key;
  const opening = (page: Page) =>
    page.getByRole("link", { name: "Open Safe Exam Browser" });
  await runs.run("configuration for staff and candidates", async () => {
    const ordinary = await newPage(browser);
    await enterCode(ordinary, code);
    await expect(opening(ordinary)).toHaveAttribute("href", /^sebs?:/);
    const link = (await opening(ordinary).getAttribute("href")) ?? "";
    const served = await ordinary.request.get(link.replace(/^seb/, "http"));
    expect(served.status()).toBe(200);
    expect((await served.body()).equals(saved)).toBe(true);
  });
  for (const [name, keys, said] of [
    [
      "another config key",
      [sha256("another"), BROWSER_EXAM_KEYS[0]],
      "This Safe Exam Browser was not opened for this examination.",
    ],
    [
      "another browser exam key",
      [configKey, sha256("version 3")],
      "This examination does not accept this version of Safe Exam Browser.",
    ],
  ] as const) {
    await runs.run(name, async () => {
      const other = await newPage(browser);
      await giveKeys(other, loaded, ...keys);
      await enterCode(other, code);
      await expect(other.getByText(said)).toBeVisible();
      // Safe Exam Browser would block it.
      await expect(opening(other)).toHaveCount(0);
    });
  }
  for (const [name, key] of [
    ["in the first version", BROWSER_EXAM_KEYS[0]],
    ["in the second version", BROWSER_EXAM_KEYS[1]],
  ] as const) {
    await runs.run(name, async () => {
      const listed = await newPage(browser);
      await giveKeys(listed, loaded, configKey, key);
      await enterCode(listed, code);
      await expectPage(listed, `Wait to be let in, ${BUDI.name}.`);
    });
  }
  const budi = await newPage(browser);
  const ways: WayOut[] = [];
  await budi.exposeFunction("provatiaWayOut", (way: WayOut) => {
    ways.push(way);
  });
  await budi.addInitScript(recordWaysOut);
  await giveKeys(budi, loaded, configKey, BROWSER_EXAM_KEYS[1]);
  await enterCode(budi, code);
  await expectPage(budi, `Wait to be let in, ${BUDI.name}.`);
  await staff(`/v1/examinations/${created.id}/admission`, {});
  await budi.getByRole("button", { name: "Start" }).click();
  await expect(budi.locator("provatia-item [part=body]")).toBeVisible();
  await answer(budi, "A");
  await runs.run("stopped in another browser", async () => {
    await budi.evaluate((name) => sessionStorage.setItem(name, ""), ORDINARY);
    await budi.reload();
    await expect(budi.locator("provatia-item")).toHaveCount(0);
    const [entry] = (
      await staff<{ data: { id: string }[] }>(
        `/v1/examinations/${created.id}/entries`,
      )
    ).data;
    const path = `/v1/examinations/${created.id}/entries/${entry?.id ?? ""}`;
    await expect
      .poll(() => staff<object>(`${path}/observation`))
      .toMatchObject({
        attempt: {
          state: "suspended",
          suspension_reason: "safe_exam_browser_required",
        },
      });
    await staff(`${path}/resumption`, {});
    await budi.evaluate((name) => sessionStorage.removeItem(name), ORDINARY);
    await budi.reload();
    const start = budi.getByRole("button", { name: "Start" });
    await expect(start.or(option(budi, "A"))).toBeVisible();
    if (await start.isVisible()) {
      await start.click();
    }
    await expect(option(budi, "A")).toBeChecked();
  });
  for (let subtest = 1; subtest < 5; subtest += 1) {
    await endPart(budi);
  }
  await endTest(budi);
  await expectPage(budi, "Done. All your answers are saved.");
  await runs.run("quit link", async () => {
    await expect(
      budi.getByRole("link", { name: "Leave Safe Exam Browser" }),
    ).toHaveAttribute("href", "quit.html");
  });
  await runs.run("no link out", () => {
    expect(waysOutOf(ways, [loaded, `blob:${origin}/`])).toEqual([]);
    return Promise.resolve();
  });
}

test("a candidate of SIMAK UI takes the five subtests in turn while a proctoring service follows the examination, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
  runs,
  request,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "simak-ui",
    test: "SIMAK UI Pascasarjana",
    candidates: [ANI],
    mark: MARK,
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  // A wrong answer costs a point in three of the five subtests.
  await expect(
    ani.getByText(
      "Can take points away in Kemampuan Verbal, Kemampuan Kuantitatif, and Kemampuan Logika. A question left unanswered takes none.",
    ),
  ).toBeVisible();
  await ani.getByRole("button", { name: "Start" }).click();
  await runs.run("five options", async () => {
    await expectOptions(ani, "ABCDE");
  });
  // The first question of Kemampuan Verbal, answered rightly: 4.
  await answer(ani, "A");

  // A proctoring service, with a credential of its own, reads the entries,
  // suspends Ani's attempt and resumes it, and follows the event log.
  await runs.run("proctoring service", async () => {
    const issued = await administrator.request.post(
      "/v1/platform-credentials",
      {
        headers: { Origin: new URL(administrator.url()).origin },
        data: {
          name: `Proctoring ${MARK}`,
          scopes: [
            "examinations:read",
            "invigilation:read",
            "invigilation:write",
            "events:read",
          ],
        },
      },
    );
    expect(issued.status()).toBe(201);
    const { secret } = (await issued.json()) as { secret: string };
    const headers = { Authorization: `Bearer ${secret}` };
    const entries = await request.get(`/v1/examinations/${id}/entries`, {
      headers,
    });
    expect(entries.status()).toBe(200);
    const [entry] = ((await entries.json()) as { data: { id: string }[] }).data;
    for (const intervention of ["suspension", "resumption"]) {
      const answered = await request.post(
        `/v1/examinations/${id}/entries/${entry?.id ?? ""}/${intervention}`,
        { headers },
      );
      expect(answered.status()).toBe(200);
    }
    const events = await request.get("/v1/events?limit=1", { headers });
    expect(events.status()).toBe(200);
  });

  // The page goes on by itself once resumed, or after Start where it
  // showed the pause.
  const start = ani.getByRole("button", { name: "Start" });
  await expect(start.or(place(ani))).toBeVisible();
  if (await start.isVisible()) {
    await start.click();
  }
  for (let subtest = 1; subtest < 5; subtest += 1) {
    await endPart(ani);
  }
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "4 of 490");
  });
  await safeExamBrowserRuns(runs, browser, administrator, id);
});

takenByEachHand({ programme: "simak-ui", test: "SIMAK UI Pascasarjana" });
