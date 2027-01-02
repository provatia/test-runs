import { expect, type Page } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import type { ObservedEntry } from "@provatia/platform-client";
import {
  answerAndEnd,
  enter,
  ESSAY,
  start,
} from "@provatia/platform-testing/candidates";
import { fillTime } from "@provatia/platform-testing/staff-screens";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  DISPLAY_NAME,
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  publishedExamination,
  administratorTest as test,
  toastOf,
} from "./support.ts";

/** What is written down of a candidate. */
const INCIDENT = "A telephone rings,\ntwice";
const INCIDENT_OF_ALL = "Fire alarm";

/** Why an invigilator ends an attempt. */
const MISCONDUCT = "A second telephone";

/** The time left, as the screens show it, in seconds. */
function secondsOf(shown: string): number {
  return shown
    .split(":")
    .reduce((seconds, part) => seconds * 60 + Number(part), 0);
}

/** The row of `name` among those who need the invigilator. */
function needOf(page: Page, name: string) {
  return page
    .locator(".staff-needs")
    .getByRole("listitem")
    .filter({ hasText: name });
}

/** Waits until the list of those who need someone is left alone. */
async function expectSettled(page: Page, names: readonly string[]) {
  await expect(
    page.locator(".staff-needs").getByRole("listitem").getByRole("link"),
  ).toHaveText([...names]);
}

for (const { language, browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/actions#Everyone suspended by mistake */
    test("candidates are admitted and refused, and their attempts paused, resumed, given time, and ended with the keyboard alone, each screen passing the screen check", async ({
      page,
      baseURL,
    }) => {
      const words = strings.invigilation;
      const mark = await importMarkedPackage();
      const { id, title, codes } = await publishedExamination(mark, 10);
      // The first two references are the beginning of one another.
      const [first, second, third, absent] = codes.slice(2);
      const tokens: string[] = [];
      for (const code of [first, second, third]) {
        tokens.push(await enter(baseURL ?? "", code?.access_code ?? ""));
      }
      const hands = handsOn(page, strings, [
        INCIDENT,
        INCIDENT_OF_ALL,
        MISCONDUCT,
        ...[0, 1, 2, 3, 4].flatMap((count) => [
          ...words.needYou(count),
          words.needYou(count).join(" "),
        ]),
      ]);
      const { heading, main, press, confirm, check, expectSaid } = hands;
      const needing = main.locator(".staff-needs").getByRole("listitem");
      const everyone = main
        .getByRole("list", { name: words.everyone })
        .getByRole("listitem");
      const rowOf = (code: typeof first) =>
        everyone.filter({ hasText: code?.reference ?? "" });
      const answer = async (code: typeof first, action: string) => {
        await press(
          words.forCandidate(action, code?.name ?? "", code?.reference ?? ""),
        );
      };

      await page.goto(`/examinations/${id}`);
      await hands.follow(strings.examinations.openInvigilation);
      await expect(heading).toHaveText(words.needYou(3).join(" "));
      await expect(page).toHaveTitle(
        `${words.title} – ${title} – ${strings.product}`,
      );
      await check();
      await answer(first, words.admit);
      const served = needing.filter({ hasText: first?.reference ?? "" });
      await expect(served).toContainText(words.served.admitted);
      // An admission is not taken back, so no button offers it.
      const undo = page.getByRole("button", { name: strings.undo });
      await expect(undo).toHaveCount(0);
      // The focus is on the next one, to be looked at before admitting.
      await expect(
        needing
          .filter({ hasText: second?.reference ?? "" })
          .getByRole("link", { name: second?.name ?? "" }),
      ).toBeFocused();
      await answer(second, words.refuse);
      await expect(
        needing.filter({ hasText: second?.reference ?? "" }),
      ).toContainText(words.served.refused);
      await answer(third, words.admit);
      // Nobody needs anyone now, and the heading says who is not here yet.
      await expect(heading).toBeFocused();
      await expect(heading).toHaveText(words.stillToCome(7));
      await expect(rowOf(first)).toContainText(words.standings.notStarted);
      await check();
      // Their candidates press Start.
      for (const token of [tokens[0], tokens[2]]) {
        await start(baseURL ?? "", token ?? "");
      }
      await expect(rowOf(first)).toContainText(/1:[0-5]\d:\d{2}/);
      await expect(rowOf(third)).toContainText(/1:[0-5]\d:\d{2}/);

      await press(words.wholeRoom);
      await check();
      await press(words.pauseEveryone(2));
      await expectSaid(words.pausedCount(2));
      // What was done is taken back where it was said, while it is said.
      await press(strings.undo);
      await expectSaid(words.resumedCount(2, 0));
      await expect(heading).toHaveText(words.stillToCome(7));

      // The screen takes it back too, for as long as they are paused.
      await press(words.wholeRoom);
      // What has just opened leaves a second press unheard for this long.
      await page.waitForTimeout(DOUBLE_CLICK_MILLISECONDS);
      await press(words.pauseEveryone(2));
      await expect(heading).toHaveText(words.allPaused(2));
      await check();
      await press(words.resumeWhole);
      await expectSaid(words.wholeResumed(undefined).slice(0, -1));
      await expect(heading).toHaveText(words.stillToCome(7));

      await press(words.wholeRoom);
      await hands.type(words.otherMinutes, "5");
      await press(words.give);
      const [five, ten] =
        language === "en"
          ? ["5 minutes", "10 minutes"]
          : ["5 menit", "10 menit"];
      await expectSaid(words.gaveEveryone(five, 2));

      await hands.type(strings.examinations.findPerson, first?.reference ?? "");
      await expect(everyone).toHaveCount(1);
      // Those served have left the list that needs the invigilator.
      await expect(page.locator(".staff-needs")).toHaveCount(0);
      await hands.follow(first?.name ?? "");
      await expect(heading).toHaveText(first?.name ?? "");
      await check();
      const standing = page.locator(".staff-lead");
      const secondsLeft = async () => {
        await expect(standing).toContainText(/\d:\d{2}:\d{2}/);
        const text = (await standing.textContent()) ?? "";
        return secondsOf(/\d:\d{2}:\d{2}/.exec(text)?.[0] ?? "");
      };
      const before = await secondsLeft();
      await press(words.moreTime);
      await check();
      await press(words.giveMinutes(ten));
      await expect.poll(secondsLeft).toBeGreaterThan(before + 300);
      await press(words.pause);
      await expectSaid(words.pausedOne(first?.name ?? ""));
      await press(words.resume);
      await expectSaid(words.resumedOne(first?.name ?? ""));

      // What is no number of minutes is refused in the words of the screen.
      await press(words.moreTime);
      await hands.type(words.otherMinutes, "x");
      await press(words.give);
      await expect(page.getByRole("alert")).toContainText(
        words.timeRules["/seconds"],
      );

      const { incidents } = strings;
      await press(incidents.record);
      await expect(page.locator(".provatia-field-error")).toHaveText([
        incidents.rules["/text"],
      ]);
      // The refused field has the focus.
      await page.keyboard.type("A telephone rings,");
      await page.keyboard.press("Enter");
      await page.keyboard.type("twice");
      await hands.open(incidents.more);
      await check();
      await press(incidents.record);
      await expectSaid(incidents.recorded);
      const recorded = main
        .getByRole("list", { name: incidents.entryRecord })
        .getByRole("listitem")
        .filter({ hasText: INCIDENT });
      await expect(recorded).toContainText(DISPLAY_NAME);
      await check();

      await press(words.end);
      await hands.type(strings.moves.reason, MISCONDUCT);
      await confirm(words.end);
      await expect(standing).toContainText(words.standings.completed);
      await expect(
        main.getByRole("list", { name: incidents.entryRecord }),
      ).toContainText(MISCONDUCT);
      await expect(page.getByRole("button", { name: words.end })).toHaveCount(
        0,
      );

      // The room holds all that was written down, and where each stands.
      await hands.follow(words.title);
      const written = main
        .getByRole("list", { name: incidents.title })
        .getByRole("listitem");
      await expect(written).toHaveCount(1);
      await expect(written).toContainText(first?.name ?? "");
      // What happened to everybody is written down once.
      await hands.follow(incidents.recordHeading);
      await hands.type(incidents.text, INCIDENT_OF_ALL);
      await check();
      await press(incidents.record);
      await expectSaid(incidents.recorded);
      await expect(
        written.filter({ hasText: incidents.wholeExamination }),
      ).toContainText(INCIDENT_OF_ALL);
      await press(words.filters.completed(1));
      await expect(everyone).toHaveCount(1);
      await press(words.filters.completed(1));
      // The list is as it was left, with the one who was sought.
      await hands.type(
        strings.examinations.findPerson,
        absent?.reference ?? "",
      );
      await expect(rowOf(absent)).toContainText(words.standings.absent);
      await check();
    });
  });
}

test("the record of an entry tells what happened, the last first, the incident of a closed examination included", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.incidents;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  const [code] = codes;
  const path = `/v1/examinations/${id}`;
  const token = await enter(baseURL ?? "", code?.access_code ?? "");
  await asStaff("POST", `${path}/entries/${code?.entry ?? ""}/admission`);
  await start(baseURL ?? "", token);
  await asStaff("POST", `${path}/entries/${code?.entry ?? ""}/time`, {
    seconds: 600,
  });
  await answerAndEnd(baseURL ?? "", token, ESSAY);
  await asStaff("POST", `${path}/close`);

  await page.goto(`/examinations/${id}`);
  await page
    .getByRole("link", { name: EXAMINATIONS.invigilation.title, exact: true })
    .click();
  await expect(
    page.getByText(EXAMINATIONS.invigilation.notOpen.closed),
  ).toBeVisible();
  await page.getByRole("link", { name: code?.name ?? "" }).click();
  const told = page
    .getByRole("list", { name: words.entryRecord })
    .getByRole("listitem");
  const { types } = words;
  await expect(told.filter({ hasText: types.time_granted })).toContainText(
    "10 minutes",
  );
  await expect(told.filter({ hasText: types.time_granted })).toContainText(
    DISPLAY_NAME,
  );
  const saved = told.filter({ hasText: types.response_saved });
  await expect(saved).toContainText(EXAMINATIONS.marking.question(3));
  await expect(saved).toContainText(ENGLISH.actors.candidate);

  // It is reported after the close, as of the minute the examination ended.
  await page.getByRole("textbox", { name: words.text }).fill("A fire alarm");
  await page.getByText(words.more).click();
  await fillTime(page, words.occurredAt, {
    year: 2090,
    month: 1,
    day: 11,
    hour: 15,
    minute: 0,
  });
  const press = () =>
    page.getByRole("button", { name: words.record }).press("Enter");
  await press();
  const time = page.getByRole("group", { name: words.occurredAt });
  await expect(time).toContainText(words.rules["/occurred_at"]);
  await expect(page.getByRole("textbox", { name: words.text })).toHaveValue(
    "A fire alarm",
  );
  await time.getByLabel("Year").fill("2020");
  await press();
  await expect(toastOf(page)).toContainText(words.recorded);
  await expect(page.getByRole("textbox", { name: words.text })).toHaveValue("");

  // What happened first stands last.
  await expect(told.last()).toContainText("A fire alarm");
  const shown = await told.allTextContents();
  const at = (type: keyof typeof types) =>
    shown.findIndex((row) => row.includes(types[type]));
  const order = [
    at("attempt_completed"),
    at("response_saved"),
    at("time_granted"),
    at("entry.admitted"),
    at("entry.waiting"),
    at("incident.recorded"),
  ];
  expect(order).toEqual([...order].sort((one, other) => one - other));
  expect(order).not.toContain(-1);
});

/** platform/staff-interface/invigilation#Candidate arrives */
test("a candidate who enters their access code is at the top of the invigilator's screen within 5 seconds, is announced, and is admitted with one press on a phone", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    2,
  );
  const [code] = codes;
  await page.setViewportSize({ width: 360, height: 640 });
  await page.goto(`/examinations/${id}/invigilation`);
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(words.stillToCome(2));

  await enter(baseURL ?? "", code?.access_code ?? "");

  // "Invigilation follows the examination": within 5 seconds.
  await expect(heading).toHaveText("1 person needs you", { timeout: 5_000 });
  const row = needOf(page, code?.reference ?? "");
  await expect(row).toContainText(code?.name ?? "");
  await expect(
    page.getByRole("status").filter({
      hasText: words.came(code?.name ?? "", code?.reference ?? ""),
    }),
  ).toHaveCount(1);
  await expect(row.getByRole("button", { name: words.refuse })).toBeVisible();
  const admit = row.getByRole("button", { name: words.admit });
  // The button is whole on the screen without a scroll, and large enough.
  const box = await admit.boundingBox();
  expect(box).not.toBeNull();
  expect((box?.y ?? 640) + (box?.height ?? 0)).toBeLessThan(640);
  expect((box?.x ?? 360) + (box?.width ?? 0)).toBeLessThanOrEqual(360);
  expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
  expect(await layoutFailures(page)).toEqual([]);

  // A press that comes with the row was meant for what stood there before, so
  // the invigilator's thumb comes down once the row has stood for a moment.
  // A press left out leaves the button, and one carried out takes it away.
  await expect(async () => {
    if ((await admit.count()) > 0) {
      await admit.click({ timeout: 500 });
    }
    await expect(row).toContainText(words.served.admitted, { timeout: 500 });
  }).toPass();
  await expect(heading).toHaveText(words.stillToCome(1));
  const { data } = await asStaff<{ readonly data: readonly ObservedEntry[] }>(
    "GET",
    `/v1/examinations/${id}/observation`,
  );
  expect(data.filter(({ state }) => state === "admitted")).toHaveLength(1);
});

/** platform/staff-interface/invigilation#Examination closed meanwhile */
test("an examination that another closes while its room is open is over in the room within 5 seconds", async ({
  page,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id } = await publishedExamination(await importMarkedPackage(), 1);
  const path = `/v1/examinations/${id}`;
  await page.goto(`/examinations/${id}/invigilation`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    words.stillToCome(1),
  );
  // Closed just after the room has read the examination, which is the
  // longest it then goes without reading it.
  await page.waitForResponse(
    (response) => new URL(response.url()).pathname === path,
  );
  await asStaff("POST", `${path}/close`);

  // "Invigilation follows the examination": within 5 seconds.
  await expect(page.getByText(words.notOpen.closed)).toBeVisible({
    timeout: 5_000,
  });
  await expect(
    page.getByRole("status").filter({ hasText: words.notOpen.closed }),
  ).toHaveCount(1);
});

/** platform/staff-interface/actions#Row that stays under the thumb */
test("the button under the thumb stays there as a candidate comes and another is served, and the served one leaves once the list is left alone", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    3,
  );
  const [first, second, late] = codes;
  for (const code of [first, second]) {
    await enter(baseURL ?? "", code?.access_code ?? "");
  }
  await page.goto(`/examinations/${id}/invigilation`);
  const admitSecond = needOf(page, second?.reference ?? "").getByRole(
    "button",
    { name: words.admit },
  );
  await expect(admitSecond).toBeVisible();
  // The screen has arrived, as the invigilator sees it.
  await page
    .locator(".staff-main")
    .evaluate(async (main) =>
      Promise.all(main.getAnimations().map(async ({ finished }) => finished)),
    );
  const before = await admitSecond.boundingBox();

  await needOf(page, first?.reference ?? "")
    .getByRole("button", { name: words.admit })
    .click();
  await expect(needOf(page, first?.reference ?? "")).toContainText(
    words.served.admitted,
  );
  await enter(baseURL ?? "", late?.access_code ?? "");
  await admitSecond.hover();
  await expect(needOf(page, late?.reference ?? "")).toBeVisible();

  expect(await admitSecond.boundingBox()).toEqual(before);
  await expectSettled(page, [second?.name ?? "", late?.name ?? ""]);
});

/**
 * platform/staff-interface/actions#Admit pressed twice
 * platform/staff-interface/actions#Enter pressed once more as the focus moves on
 */
test("Admit pressed twice, by taps or by keys, admits one candidate and opens nobody's page, the focus goes on to the next one's name, and the admission is said", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    3,
  );
  const [first, second, third] = codes;
  for (const code of codes) {
    await enter(baseURL ?? "", code.access_code);
  }
  await page.clock.install();
  await page.goto(`/examinations/${id}/invigilation`);
  const admitOf = (code: typeof first) =>
    needOf(page, code?.reference ?? "").getByRole("button", {
      name: words.admit,
    });
  const nameOf = (code: typeof first) =>
    needOf(page, code?.reference ?? "").getByRole("link", {
      name: code?.name ?? "",
    });
  await expect(admitOf(first)).toBeVisible();
  const box = await admitOf(first).boundingBox();
  const x = (box?.x ?? 0) + (box?.width ?? 0) / 2;
  const y = (box?.y ?? 0) + (box?.height ?? 0) / 2;
  const observation = `/v1/examinations/${id}/observation`;
  const admitted = async () =>
    (
      await asStaff<{ readonly data: readonly ObservedEntry[] }>(
        "GET",
        observation,
      )
    ).data
      .filter(({ state }) => state === "admitted")
      .map(({ reference }) => reference)
      .toSorted();
  // Any request a press made is answered before the screen reads the room
  // again.
  const readAgain = async () => {
    await page.waitForResponse(
      (response) => new URL(response.url()).pathname === observation,
    );
  };

  // A thumb that taps twice at once, and again once the first is admitted.
  await page.mouse.dblclick(x, y);
  await expect.poll(admitted).toEqual([first?.reference]);
  await expect(nameOf(second)).toBeFocused();
  await page.mouse.click(x, y);
  await readAgain();
  expect(await admitted()).toEqual([first?.reference]);
  await expect(needOf(page, first?.reference ?? "")).toHaveText(
    new RegExp(`${words.served.admitted}$`),
  );
  await expect(page.locator(".staff-main [role=status]")).toContainText([
    "",
    `${words.served.admitted} ${first?.name ?? ""}`,
  ]);

  // Enter pressed twice on the second's Admit, and once more as the focus has
  // moved: the clock of the page stands still, however slow the machine is.
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1_000);
  await admitOf(second).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect.poll(admitted).toEqual([first?.reference, second?.reference]);
  await expect(nameOf(third)).toBeFocused();
  await page.keyboard.press("Enter");
  await page.clock.runFor(DOUBLE_CLICK_MILLISECONDS + 1);
  await page.clock.resume();
  await readAgain();
  expect(await admitted()).toEqual([first?.reference, second?.reference]);
  await expect(nameOf(third)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    third?.name ?? "",
  );
});

/** platform/staff-interface/invigilation#Admitted and not started */
test("entries admitted and not started stand as such beside the one whose candidate started, with its time", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    3,
  );
  const tokens: string[] = [];
  for (const code of codes) {
    tokens.push(await enter(baseURL ?? "", code.access_code));
  }
  await page.goto(`/examinations/${id}/invigilation`);
  await page
    .getByRole("button", { name: words.admitEveryone(3) })
    .press("Enter");
  await expect(toastOf(page)).toContainText(words.admittedCount(3));

  await start(baseURL ?? "", tokens[0] ?? "");

  const everyone = page
    .getByRole("list", { name: words.everyone })
    .getByRole("listitem");
  // "Invigilation follows the examination": within 5 seconds.
  await expect(
    everyone.filter({ hasText: words.standings.notStarted }),
  ).toHaveCount(2, { timeout: 5_000 });
  await expect(
    everyone.filter({ hasText: codes[0]?.reference ?? "" }),
  ).toContainText(/1:[0-5]\d:\d{2}/);
});

/** platform/staff-interface/invigilation#Admission of all who wait to start */
test("the button that admits everyone stands under exactly those it admits, and a candidate who moves to another computer stands apart and waits on", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    3,
  );
  const [moving, ...others] = codes;
  const path = `/v1/examinations/${id}`;
  const earlier = await enter(baseURL ?? "", moving?.access_code ?? "");
  await asStaff("POST", `${path}/entries/${moving?.entry ?? ""}/admission`);
  await start(baseURL ?? "", earlier);
  await enter(baseURL ?? "", moving?.access_code ?? "");
  for (const other of others) {
    await enter(baseURL ?? "", other.access_code);
  }

  await page.goto(`/examinations/${id}/invigilation`);
  const row = needOf(page, moving?.reference ?? "");
  const group = (name: string) =>
    page.getByRole("list", { name }).getByRole("listitem");
  await expect(group(words.waitingToStart)).toHaveCount(2);
  await expect(group(words.lookAtEach)).toHaveCount(1);
  await expect(group(words.lookAtEach)).toContainText(moving?.name ?? "");
  // It is the next thing after the last of its rows.
  await expect(
    page.locator(
      `ul[aria-label="${words.waitingToStart}"] + button:text-is("${words.admitEveryone(2)}")`,
    ),
  ).toBeVisible();
  await expect(row).toContainText(words.isMoving);
  await page
    .getByRole("button", { name: words.admitEveryone(2) })
    .press("Enter");
  await expect(toastOf(page)).toContainText(words.admittedCount(2));
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "1 person needs you",
  );

  await row.getByRole("button", { name: words.admit }).click();
  await expect(row).toContainText(words.served.admitted);
  const { data } = await asStaff<{ readonly data: readonly ObservedEntry[] }>(
    "GET",
    `${path}/observation`,
  );
  expect(data.map(({ state }) => state)).toEqual([
    "admitted",
    "admitted",
    "admitted",
  ]);
});
