import { expect, type Locator, type Page } from "@playwright/test";
import { testCatEngineCredentials } from "@provatia/kernel-testing/cat-engine";
import type { Entry, Examination } from "@provatia/platform-client";
import { enter } from "@provatia/platform-testing/candidates";
import { reach } from "@provatia/platform-testing/screen-check";
import { clockTime, fillTime } from "@provatia/platform-testing/staff-screens";
import {
  asStaff,
  importPackage,
} from "@provatia/platform-testing/staff-session";

import { ENGLISH as NEEDS } from "../../src/locales/access-needs/english.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  checkScreen,
  createDraft,
  DATA,
  declaring,
  givenOutcome,
  groupMarked,
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  markedDraft,
  packageFile,
  publishedExamination,
  registerMarked,
  administratorTest as test,
  testTitled,
  toastOf,
  uniqueMark,
} from "./support.ts";

/** The time zone the browsers of the tests are in. */
const TIME_ZONE = "Asia/Jakarta";

test.use({ timezoneId: TIME_ZONE });

/**
 * A day to come, by a clock in the browsers' time zone: far enough to be
 * called by its date, whenever the tests run.
 */
const COMING = clockTime(new Date(Date.now() + 30 * 86_400_000), TIME_ZONE);

/** Presses the save button of the settings in English. */
async function save(page: Page): Promise<void> {
  await page
    .getByRole("button", { name: ENGLISH.save, exact: true })
    .press("Enter");
}

/** What the screens show in English. */
const STRINGS = LANGUAGES[0].strings;

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/examinations#Slips for a class */
    test("an examination is created, given candidates, published, its access codes printed, changed, closed, and deleted with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(180_000);
      const words = strings.examinations;
      const mark = await importMarkedPackage();
      const candidates = await registerMarked(mark, 3);
      const [one] = candidates;
      await groupMarked(mark, candidates.slice(0, 2));
      // Who is of no group, and so entered by name.
      const name = candidates[2]?.name ?? "";
      // One that stays in the list once the other is deleted.
      const kept = await markedDraft(mark);
      const usual = `${mark} Mars examination, Year 12 ${mark}`;
      const renamed = `Mars again, ${mark}`;
      const hands = handsOn(page, strings, [
        // The sentence, whose blanks are buttons between its words.
        /^(kepada|selama|to|for|, for|at|pukul|,|\.)$/,
        // The browser's own names of the parts of a date and a time.
        /^(dd|mm|yyyy|hh|tttt|AM|PM)$/i,
      ]);
      const { heading, main, press, follow, confirm, check, expectSaid } =
        hands;
      /** Opens the blank `blank` of the sentence and chooses `choice`. */
      const fill = async (blank: string, choice: string) => {
        await press(blank);
        await press(choice);
      };

      await page.goto("/examinations");
      await expect(heading).toHaveText(strings.areas.examinations);
      await page.keyboard.press("n");
      await expect(heading).toHaveText(words.create);
      await press(words.submitCreate);
      await expect(page.getByText(words.rules["/test"]).first()).toBeVisible();
      await expect(page.getByText(words.whomRule).first()).toBeVisible();
      await check();
      await press(words.whichTest);
      await hands.type(words.findTest, mark);
      await check();
      await press(`${mark} Mars examination`);
      await press(words.whom);
      await reach(
        page,
        page.getByRole("checkbox", { name: `Year 12 ${mark}` }),
      );
      await page.keyboard.press("Space");
      await check();
      await page.keyboard.press("Escape");
      await fill(words.reads.score, words.reads.score_and_responses);
      await check();
      await press(words.submitCreate);

      // Its title is that of the test and the group, and both are entered.
      await expect(heading).toHaveText(usual);
      await expect(main).toContainText(words.stages.draft);
      await check();
      await follow(strings.areas.candidates);
      await expect(main).toContainText(words.enteredCount(2));
      // One field finds who is entered and who is not yet.
      await hands.type(words.findOrAdd, `${mark}-`);
      await expect(main).toContainText(words.enteredCount(2));
      await expect(
        main
          .getByRole("list", { name: words.notEnteredYet })
          .getByRole("listitem"),
      ).toHaveCount(1);
      await check();
      await press(strings.candidates.addMember(name));
      await expectSaid(words.entered(1));
      await expect(main).toContainText(words.enteredCount(3));
      await press(words.removeCandidate(name));
      await expectSaid(words.removed(name));
      await expect(main).toContainText(words.enteredCount(2));
      await press(strings.undo);
      await expect(main).toContainText(words.enteredCount(3));
      await check();
      await follow(words.doneAdding);

      // The button names for how many, and is the one press that publishes.
      await expect(
        page.getByRole("list", { name: words.fixedByPublication }),
      ).toContainText(words.releasedWhen.by_staff);
      await press(words.publish(3));
      await expectSaid(words.isPublished);
      await expect(heading).toBeFocused();
      await expect(main).toContainText(words.stages.published);
      // The stage is said, the focus having left it.
      await expect(
        main.getByRole("status").filter({ hasText: words.stages.published }),
      ).toHaveCount(1);
      await check();

      await follow(words.shareCodes);
      await expect(heading).toHaveText(words.accessCodes);
      await expect(
        main.getByRole("list", { name: words.accessCodes }).locator("code"),
      ).toHaveCount(3);
      await check();
      // Printed, the page is a slip for each candidate.
      await page.emulateMedia({ media: "print" });
      const slips = page.locator(".staff-slips li");
      await expect(slips).toHaveCount(3);
      const slip = slips.filter({ hasText: one?.reference ?? "" });
      const code = (await slip.locator("code").textContent()) ?? "";
      expect(code).toMatch(DATA.accessCode);
      for (const fact of [
        one?.name ?? "",
        usual,
        /\w{3}, \d{1,2} \w{3} 20\d{2}/,
        `, ${TIME_ZONE}`,
        "/candidate/",
      ]) {
        await expect(slip).toContainText(fact);
      }
      await expect(slips.first().locator("img")).toBeVisible();
      await expect(page.getByRole("button")).toHaveCount(0);
      await expect(page.getByRole("link")).toHaveCount(0);
      await page.emulateMedia({ media: "screen" });
      const first = main
        .getByRole("list", { name: words.accessCodes })
        .getByRole("listitem")
        .filter({ hasText: `${mark}-1` });
      const before = (await first.locator("code").textContent()) ?? "";
      await press(words.replaceCodeOf(one?.name ?? ""));
      await confirm(words.replaceCode);
      await expectSaid(words.codeReplaced(one?.name ?? ""));
      await expect(first.locator("code")).not.toHaveText(before);
      const downloaded = page.waitForEvent("download");
      await press(words.saveAccessCodes);
      expect((await downloaded).suggestedFilename()).toBe(
        `${words.accessCodesFile}.csv`,
      );

      await follow(usual);
      await follow(words.settings);
      await expect(heading).toHaveText(words.settings);
      // A published examination keeps its test and its attempt limit.
      await expect(
        page.getByRole("textbox", { name: words.attemptLimit }),
      ).toHaveCount(0);
      await expect(main).toContainText(words.changePurpose.published);
      await check();
      await hands.type(words.title, renamed);
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(renamed);

      await follow(strings.areas.candidates);
      const third = hands.row(`${mark}-3`);
      await press(words.withdrawCandidate(name));
      await expectSaid(words.withdrawn(name));
      await expect(third).toContainText(words.entryStates.withdrawn);
      // The focus stays with the row, whose last button is now the way
      // back, after the one that opens what its items read.
      const back = third.getByRole("button").last();
      await expect(back).toHaveAccessibleName(words.reinstateCandidate(name));
      await expect(back).toBeFocused();
      await check();
      await press(words.reinstateCandidate(name));
      await expectSaid(words.reinstated(name));
      await expect(third).toContainText(words.entryStates.absent);
      await check();
      await press(words.withdrawCandidate(name));
      await expect(third).toContainText(words.entryStates.withdrawn);
      await follow(renamed);

      await press(strings.more);
      await check();
      await press(words.close);
      await confirm(words.close);
      await expectSaid(words.isClosed(renamed));
      await expect(main).toContainText(words.stages.done);
      await check();

      await press(strings.more);
      await press(words.delete);
      await confirm(words.delete);
      await expect(heading).toHaveText(strings.areas.examinations);
      await expectSaid(words.isDeleted(renamed));
      await expect(
        page.getByRole("link", { name: kept.title, exact: true }),
      ).toBeVisible();
      await expect(page.getByRole("link", { name: renamed })).toHaveCount(0);
      await check();
    });
  });
}

/** platform/staff-interface/actions#Invalid window */
test("an examination that closes before it opens keeps what was entered, with the reason beside the closing time", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  const draft = await markedDraft(mark);
  await page.goto(`/examinations/${draft.id}/settings`);
  await page.getByRole("textbox", { name: words.title }).fill("Mars, late");
  const day = { ...COMING, minute: 0 };
  await fillTime(page, words.opensAt, { ...day, hour: 15 });
  await fillTime(page, words.closesAt, { ...day, hour: 13 });
  await save(page);

  const closing = page.getByRole("group", { name: words.closesAt });
  await expect(page.locator(".provatia-field-error")).toHaveCount(1);
  await expect(closing).toContainText(words.rules["/closes_at"]);
  await expect(page.getByRole("textbox", { name: words.title })).toHaveValue(
    "Mars, late",
  );
  await expect(closing.getByLabel("Hour")).toHaveValue("13");
  await expect(closing.getByLabel("Year")).toHaveValue(String(COMING.year));
  const opening = page.getByRole("group", { name: words.opensAt });
  await expect(opening.getByLabel("Hour")).toHaveValue("15");
  // Nothing of the refused change is kept by the platform.
  const held = await asStaff<Examination>(
    "GET",
    `/v1/examinations/${draft.id}`,
  );
  expect(held.title).toBe(draft.title);
});

test("a draft ranks its entries by the scores chosen, and its candidates see their rank where checked", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  const draft = await markedDraft(mark);
  await page.goto(`/examinations/${draft.id}/settings`);
  await expect(page.getByText(words.noRank)).toBeVisible();
  await page
    .getByRole("combobox", { name: words.rankOutcome })
    .selectOption("SCORE");
  await page
    .getByRole("button", { name: words.addToRank, exact: true })
    .press("Enter");
  await expect(page.getByText(words.rankInOrder)).toBeVisible();
  await page.getByRole("checkbox", { name: words.rankShown }).check();
  await save(page);

  await expect
    .poll(
      async () =>
        (await asStaff<Examination>("GET", `/v1/examinations/${draft.id}`))
          .rank,
    )
    .toEqual({ outcomes: ["SCORE"], shown_to_candidates: true });
});

/**
 * platform/ranks#Cut of Seleksi Kedinasan
 * platform/ranks#Multiple of three decimals
 */
test("a draft's rank is given a cut of a multiple of its places, and a multiple of three decimals is refused beside it", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const label =
    "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13";
  const mark = await importMarkedPackage();
  const draft = await markedDraft(mark);
  await page.goto(`/examinations/${draft.id}/settings`);
  await page
    .getByRole("combobox", { name: words.rankOutcome })
    .selectOption("SCORE");
  await page
    .getByRole("button", { name: words.addToRank, exact: true })
    .press("Enter");
  await page.getByRole("checkbox", { name: words.cut }).check();
  await page.getByRole("textbox", { name: words.cutPlaces }).fill("120");
  const multiple = page.getByRole("textbox", { name: words.cutMultiple });
  await multiple.fill("1.125");
  await page.getByRole("textbox", { name: words.cutLabel }).fill(label);
  await save(page);

  await expect(page.locator(".provatia-field-error")).toHaveText([
    words.rankRules.multiple,
  ]);
  await checkScreen(page, STRINGS, Object.values(DATA));
  await multiple.fill("3");
  await save(page);
  await expect
    .poll(
      async () =>
        (await asStaff<Examination>("GET", `/v1/examinations/${draft.id}`))
          .rank,
    )
    .toEqual({
      outcomes: ["SCORE"],
      shown_to_candidates: false,
      cut: { places: 120, multiple: 3, label },
    });
});

/** platform/entries#Context of an entry */
test("the subjects a candidate chose are given to their entry, and to no other", async ({
  page,
}) => {
  const { context } = ENGLISH;
  const { examinations: words } = EXAMINATIONS;
  const mark = await importMarkedPackage([
    declaring(
      '<qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/>',
    ),
  ]);
  const { id, candidates } = await publishedExamination(mark, 2);
  const [chose] = candidates;
  if (chose === undefined) {
    throw new Error("the examination has candidates");
  }
  await page.goto(`/examinations/${id}/candidates`);
  await page
    .getByRole("button", { name: words.entryContextOf(chose.name) })
    .click();
  await page.getByRole("button", { name: context.addVariable }).click();
  await page
    .getByRole("textbox", { name: context.variableName })
    .fill("SUBJECTS");
  await page
    .getByRole("combobox", { name: context.variableType })
    .selectOption("identifiers");
  await page
    .getByRole("textbox", { name: context.variableValue })
    .fill("physics biology");
  await page.getByRole("button", { name: ENGLISH.save, exact: true }).click();
  await expect(toastOf(page)).toContainText(words.contextSaved(chose.name));

  const { data } = await asStaff<{ readonly data: readonly Entry[] }>(
    "GET",
    `/v1/examinations/${id}/entries`,
  );
  expect(
    data.map(({ candidate_record: record, context_values: values }) => [
      record === chose.id,
      values,
    ]),
  ).toEqual(
    expect.arrayContaining([
      [true, { SUBJECTS: { list: { identifier: ["physics", "biology"] } } }],
      [false, undefined],
    ]),
  );
});

/** platform/entries#Accommodation of PPPK */
test("a candidate is given time of their own for a section of the test before they start", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  const { id, candidates } = await publishedExamination(mark, 1);
  const [given] = candidates;
  if (given === undefined) {
    throw new Error("the examination has a candidate");
  }
  await page.goto(`/examinations/${id}/candidates`);
  await page
    .getByRole("button", { name: words.additionalTimeFor(given.name) })
    .click();
  await page
    .getByRole("textbox", { name: words.additionalTimeOf("Moons") })
    .fill("7:30");
  await page.getByRole("button", { name: ENGLISH.save, exact: true }).click();
  await expect(toastOf(page)).toContainText(words.contextSaved(given.name));

  const { data } = await asStaff<{ readonly data: readonly Entry[] }>(
    "GET",
    `/v1/examinations/${id}/entries`,
  );
  expect(data[0]?.additional_seconds).toEqual({ S1: 450 });
});

test("context values too long in all are refused beside the variables, which take the focus", async ({
  page,
}) => {
  const { context } = ENGLISH;
  const mark = await importMarkedPackage([
    declaring(
      '<qti-context-declaration identifier="cohort" cardinality="single" base-type="string"/>',
    ),
  ]);
  const draft = await markedDraft(mark);
  await page.goto(`/examinations/${draft.id}/settings`);
  await page.getByRole("button", { name: context.addVariable }).press("Enter");
  await page
    .getByRole("textbox", { name: context.variableName })
    .fill("cohort");
  // The values of an examination take 65,536 bytes of JSON at most.
  await page
    .getByRole("textbox", { name: context.variableValue })
    .fill("n".repeat(65_536));
  await save(page);
  const variables = page.getByRole("group", { name: context.variables });
  await expect(variables.getByRole("alert")).toHaveText(context.variablesRule);
  await expect(variables.locator("[data-refused]")).toBeFocused();
});

test("a draft is given an end and the context of its attempts, and loses them again", async ({
  page,
}) => {
  const { context } = ENGLISH;
  const { examinations: words } = EXAMINATIONS;
  const mark = await importMarkedPackage([
    declaring(
      '<qti-context-declaration identifier="cohort" cardinality="single" base-type="string"/><qti-context-declaration identifier="room" cardinality="single" base-type="string"/>',
    ),
  ]);
  const draft = await markedDraft(mark, {
    context_values: {
      cohort: { base: { string: "north" } },
      room: { base: { string: "4" } },
    },
  });
  const path = `/v1/examinations/${draft.id}`;
  const screen = `/examinations/${draft.id}/settings`;
  await page.goto(screen);
  await fillTime(page, words.endsAt, {
    year: 2090,
    month: 1,
    day: 11,
    hour: 15,
    minute: 0,
  });
  // An entry's attempt is taken in its room, which the examination does not
  // state.
  await expect(
    page.getByRole("textbox", { name: context.environment }),
  ).toHaveCount(0);
  await page
    .getByRole("textbox", { name: context.variableValue })
    .nth(1)
    .fill("4B");
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  expect(await asStaff<Examination>("GET", path)).toMatchObject({
    ends_at: "2090-01-11T08:00:00Z",
    context_values: {
      cohort: { base: { string: "north" } },
      room: { base: { string: "4B" } },
    },
  });

  await page.goto(screen);
  const end = page.getByRole("group", { name: words.endsAt });
  const opening = page.getByRole("group", { name: words.opensAt });
  const clear = async (time: Locator, ...parts: readonly string[]) => {
    for (const part of parts) {
      await time.getByLabel(part).fill("");
    }
  };
  // A time half entered, or missing where there has to be one, is no time, and
  // is asked for rather than dropped.
  await clear(end, "Day");
  await clear(opening, "Day", "Month", "Year", "Hour", "Minute");
  await save(page);
  await expect(end).toContainText(words.rules["/ends_at"]);
  await expect(opening).toContainText(words.rules["/opens_at"]);
  await clear(end, "Month", "Year", "Hour", "Minute");
  await fillTime(
    page,
    words.opensAt,
    clockTime(new Date(draft.opens_at), TIME_ZONE),
  );
  for (const name of ["cohort", "room"]) {
    await page
      .getByRole("button", { name: context.removeVariable(name) })
      .press("Enter");
  }
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  const held = await asStaff<Examination>("GET", path);
  expect(held.ends_at ?? null).toBeNull();
  expect(held.context_values ?? {}).toEqual({});
});

test("marking by two markers asks for what goes with it, is shown, and is changed back to one", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  const draft = await markedDraft(mark);
  const path = `/v1/examinations/${draft.id}`;
  const screen = `/examinations/${draft.id}/settings`;
  await page.goto(screen);
  const choose = (label: string) =>
    page.getByRole("radio", { name: label }).check();
  await choose(words.twoMarkers);
  await save(page);
  await expect(page.locator(".provatia-field-error")).toHaveText([
    words.rules["/marking/tolerance"],
    words.rules["/marking/resolution"],
  ]);
  await page.getByRole("textbox", { name: words.tolerance }).fill("1.5");
  await page
    .getByRole("combobox", { name: words.resolution })
    .selectOption("mean");
  await checkScreen(page, STRINGS, Object.values(DATA));
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  expect(await asStaff<Examination>("GET", path)).toMatchObject({
    marking: { markers: 2, tolerance: 1.5, resolution: "mean" },
  });

  await page.goto(screen);
  await choose(words.oneMarker);
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  const held = await asStaff<Examination>("GET", path);
  expect(held.marking).toEqual({ markers: 1 });
});

/**
 * platform/staff-interface/examinations#Score board switch
 * platform/staff-interface/examinations#Board of results released by staff
 */
test("a score board is offered where results are seen at the end, beside its address and what it discloses, and turned on", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const draft = await markedDraft(await importMarkedPackage());
  await page.goto(`/examinations/${draft.id}/settings`);
  const group = page.getByRole("group", { name: words.scoreBoard });
  await expect(group.getByText(words.boardNeeds)).toBeVisible();
  await expect(group.getByRole("checkbox")).toHaveCount(0);

  await page
    .getByRole("radio", { name: words.releasedWhen.at_completion })
    .check();
  const shown = group.getByRole("checkbox", { name: words.boardShown });
  await expect(shown).toHaveAccessibleDescription(words.boardWarning);
  await expect(
    group.getByText(`/candidate/board.html#${draft.id}`, { exact: false }),
  ).toBeVisible();
  await shown.check();
  await checkScreen(page, STRINGS, [
    ...Object.values(DATA),
    new RegExp(`/candidate/board\\.html#${draft.id}$`),
  ]);
  await save(page);

  await expect
    .poll(
      async () =>
        (await asStaff<Examination>("GET", `/v1/examinations/${draft.id}`))
          .score_board,
    )
    .toBe(true);
});

/**
 * Staff who may state cohort scores reach them from the results of a
 * draft's settings, before any is stated, and state one there.
 */
test("a draft's results lead to its cohort scores, where one is stated", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const cohort = EXAMINATIONS.results.cohort;
  const mark = await importMarkedPackage([givenOutcome("SCORE_STD")]);
  const draft = await markedDraft(mark);
  await page.goto(`/examinations/${draft.id}/settings`);
  await expect(page.getByText(words.cohortStated(0))).toBeVisible();
  await page.getByRole("link", { name: words.changeCohortScores }).click();

  await page.getByRole("button", { name: cohort.add }).click();
  const first = page.getByRole("group", { name: cohort.scoreNumber(1) });
  await first.getByRole("textbox", { name: cohort.target }).fill("SCORE_STD");
  await first.getByRole("textbox", { name: cohort.source }).fill("SCORE");
  await first.getByRole("textbox", { name: cohort.mean }).fill("500");
  await first.getByRole("textbox", { name: cohort.deviation }).fill("100");
  await page.getByRole("button", { name: cohort.save }).click();

  await expect
    .poll(
      async () =>
        (await asStaff<Examination>("GET", `/v1/examinations/${draft.id}`))
          .cohort_scores,
    )
    .toEqual([
      {
        method: "standardised",
        source: "SCORE",
        mean: 500,
        standard_deviation: 100,
        target: "SCORE_STD",
      },
    ]);
  await page.goto(`/examinations/${draft.id}/settings`);
  await expect(page.getByText(words.cohortStated(1))).toBeVisible();
});

/**
 * platform/admission#Examination that admits automatically
 * platform/staff-interface/examinations#Admission of a published examination
 */
test("a draft is set to admit its candidates by their codes, and a published examination says who admits them and that it stays", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const draft = await markedDraft(await importMarkedPackage());
  const path = `/v1/examinations/${draft.id}`;
  const screen = `/examinations/${draft.id}/settings`;
  await page.goto(screen);
  await page.getByRole("radio", { name: words.admissions.automatic }).check();
  await checkScreen(page, STRINGS, Object.values(DATA));
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  expect((await asStaff<Examination>("GET", path)).admitted_by).toBe(
    "automatic",
  );

  await page.goto(screen);
  await expect(
    page.getByRole("radio", { name: words.admissions.automatic }),
  ).toBeChecked();

  const published = await publishedExamination(await importMarkedPackage(), 1);
  await page.goto(`/examinations/${published.id}/settings`);
  await expect(
    page.getByText(words.admissionFixed(words.admissions.invigilator)),
  ).toBeVisible();
  await expect(
    page.getByRole("radio", { name: words.admissions.automatic }),
  ).toHaveCount(0);
  await expect(page.getByRole("textbox", { name: words.title })).toBeEditable();
});

/** platform/admission#Check of a test with spoken answers */
test("a draft is set to have its candidates check their sound and microphone before Start, and a published examination says what they check and that it stays", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const check = words.deviceChecks.sound_and_microphone;
  const draft = await markedDraft(await importMarkedPackage());
  const screen = `/examinations/${draft.id}/settings`;
  await page.goto(screen);
  await page
    .getByRole("radiogroup", { name: words.deviceCheck })
    .getByRole("radio", { name: check })
    .check();
  await checkScreen(page, STRINGS, Object.values(DATA));
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  expect(
    (await asStaff<Examination>("GET", `/v1/examinations/${draft.id}`))
      .device_check,
  ).toBe("sound_and_microphone");

  await page.goto(screen);
  await expect(page.getByRole("radio", { name: check })).toBeChecked();

  const published = await publishedExamination(await importMarkedPackage(), 1);
  await page.goto(`/examinations/${published.id}/settings`);
  await expect(
    page.getByText(words.deviceCheckFixed(words.deviceChecks.none)),
  ).toBeVisible();
  await expect(page.getByRole("radio", { name: check })).toHaveCount(0);
});

test("a draft is set to end only once every question is answered, to warn at 1 minute, and to offer high contrast, among the settings of the question screen, and a published examination says that the first two stay", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const draft = await markedDraft(await importMarkedPackage());
  const path = `/v1/examinations/${draft.id}`;
  const screen = `/examinations/${draft.id}/settings`;
  await page.goto(screen);
  const group = page.getByRole("group", { name: words.questionScreen });
  await group.getByRole("checkbox", { name: words.endWaits }).check();
  await group.getByRole("textbox", { name: words.warningMinutes }).fill("1");
  await group
    .getByRole("checkbox", { name: NEEDS.supports["high-contrast"].label })
    .check();
  await group.locator("summary", { hasText: NEEDS.more(0) }).press("Enter");
  await checkScreen(page, STRINGS, Object.values(DATA));
  // platform/staff-interface/examinations#Same words in the settings
  for (const { label } of Object.values(NEEDS.supports)) {
    await expect(group.getByRole("checkbox", { name: label })).toBeVisible();
  }
  for (const label of [NEEDS.time, NEEDS.breaks, NEEDS.interfaceLanguage]) {
    await expect(group.getByLabel(label)).toHaveCount(0);
  }
  await save(page);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(draft.title);
  const held = await asStaff<Examination>("GET", path);
  expect([held.end_waits_for_answers, held.time_warning_minutes]).toEqual([
    true,
    1,
  ]);
  expect(held.offered_needs).toEqual([{ support: "high-contrast" }]);

  const published = await publishedExamination(await importMarkedPackage(), 1);
  await page.goto(`/examinations/${published.id}/settings`);
  await expect(page.getByText(words.endFreeFixed)).toBeVisible();
  await expect(page.getByText(words.warningMinutesFixed(5))).toBeVisible();
  await expect(
    page.getByRole("checkbox", { name: words.endWaits }),
  ).toHaveCount(0);
});

test("a candidate who has entered their access code meanwhile is not withdrawn, and the screen says why", async ({
  page,
  baseURL,
}) => {
  const { examinations: words } = EXAMINATIONS;
  const { problems } = ENGLISH;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  const [code] = codes;
  const name = code?.name ?? "";
  await page.goto(`/examinations/${id}/candidates`);
  await page
    .getByRole("button", { name: words.withdrawCandidate(name) })
    .focus();
  await enter(baseURL ?? "", code?.access_code ?? "");
  await page.keyboard.press("Enter");
  await expect(page.getByText(problems.entry_waiting)).toBeVisible();
  await expect(
    page.getByRole("listitem").filter({ hasText: name }),
  ).toContainText(words.entryStates.waiting);
});

test("an adaptive test is published with the credentials of its CAT engine, asked for once the kernel names it", async ({
  page,
}) => {
  const { catEngines } = ENGLISH;
  const { examinations: words } = EXAMINATIONS;
  const mark = uniqueMark();
  await groupMarked(mark, await registerMarked(mark, 2));
  await importPackage(new Uint8Array(packageFile("adaptive").buffer));
  const offered = await testTitled("Adaptive planets");
  const draft = await createDraft(offered, { title: `Adaptive, ${mark}` });
  await page.goto(`/examinations/${draft.id}/candidates`);
  await page.getByRole("button", { name: words.addGroup }).click();
  await page.getByRole("button", { name: `Year 12 ${mark}` }).click();
  await expect(toastOf(page)).toContainText(words.entered(2));
  await page.getByRole("link", { name: words.doneAdding }).click();

  const publish = page.getByRole("button", {
    name: words.publish(2),
    exact: true,
  });
  const engines = page.getByRole("group", { name: catEngines.title });
  await expect(engines).toHaveCount(0);
  await publish.press("Enter");
  const credentials = testCatEngineCredentials();
  await expect(engines.getByRole("alert")).toContainText(credentials.engine);
  await engines
    .getByRole("button", { name: catEngines.addEngine })
    .press("Enter");
  const {
    engine,
    token_endpoint: tokenEndpoint,
    client_id: clientId,
    client_secret: clientSecret,
  } = credentials;
  for (const [label, value] of [
    [catEngines.engine, engine],
    [catEngines.tokenEndpoint, tokenEndpoint],
    [catEngines.clientId, clientId],
    [catEngines.clientSecret, clientSecret],
  ] as const) {
    await engines.getByLabel(label, { exact: true }).fill(value);
  }
  await publish.press("Enter");
  await expect(toastOf(page)).toContainText(words.isPublished);
  const held = await asStaff<Examination>(
    "GET",
    `/v1/examinations/${draft.id}`,
  );
  expect(held.state).toBe("published");
});

/** platform/staff-interface/examinations#Practice test released at once, as it is created */
test("a practice test is created with its results released as each candidate ends, without its settings being opened, and another is made like it", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  await page.goto("/examinations/new");
  const blank = (name: string) =>
    page.locator(".staff-sentence").getByRole("button", { name }).first();
  await blank(words.whichTest).click();
  await page.getByLabel(words.findTest).fill(mark);
  await page.getByRole("button", { name: `${mark} Mars examination` }).click();
  await blank(words.whom).click();
  await page.getByRole("button", { name: words.later }).click();
  await page.getByText(words.moreSettings, { exact: true }).click();
  await page.getByLabel(words.releasedWhen.at_completion).check();
  const created = page.waitForResponse(
    (answer) =>
      answer.request().method() === "POST" &&
      new URL(answer.url()).pathname === "/v1/examinations",
  );
  await page.getByRole("button", { name: words.submitCreate }).click();
  expect(await (await created).json()).toMatchObject({
    state: "draft",
    results_released: "at_completion",
  });

  // Another like it takes its settings, and asks for who takes it.
  await page.getByRole("button", { name: ENGLISH.more }).click();
  await page.getByRole("link", { name: words.makeLike }).click();
  await expect(
    page.getByText(words.likeness(`${mark} Mars examination`)),
  ).toBeVisible();
  await expect(page.getByLabel(words.releasedWhen.at_completion)).toBeChecked();
  await blank(words.whom).click();
  await page.getByRole("button", { name: words.later }).click();
  const another = page.waitForResponse(
    (answer) =>
      answer.request().method() === "POST" &&
      new URL(answer.url()).pathname === "/v1/examinations",
  );
  await page.getByRole("button", { name: words.submitCreate }).click();
  expect(await (await another).json()).toMatchObject({
    state: "draft",
    title: `${mark} Mars examination`,
    results_released: "at_completion",
  });
});

/** platform/staff-interface/accessibility#Opening time entered in Jakarta */
test("an opening time entered in Jakarta is sent in UTC, and the page names the time zone", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const two = (part: number) => String(part).padStart(2, "0");
  const date = [COMING.year, two(COMING.month), two(COMING.day)].join("-");
  const mark = await importMarkedPackage();
  await page.goto("/examinations/new");
  await expect(page.getByText(ENGLISH.shell.timeZone(TIME_ZONE))).toBeVisible();
  const blank = (name: string | RegExp) =>
    page.locator(".staff-sentence").getByRole("button", { name }).first();
  await blank(words.whichTest).click();
  await page.getByLabel(words.findTest).fill(mark);
  await page.getByRole("button", { name: `${mark} Mars examination` }).click();
  await blank(words.whom).click();
  await page.getByRole("button", { name: words.later }).click();
  await blank(/^(tomorrow|\w{3},? \d{1,2} \w{3,4})/).click();
  await page.getByLabel(words.anotherDay).fill(date);
  await page.keyboard.press("Escape");
  await blank("08:00").click();
  await page.getByLabel(words.anotherTime).fill("15:00");
  await page.keyboard.press("Escape");
  await blank("3 hours").click();
  await page.getByRole("button", { name: "2 hours" }).click();
  await expect(
    page.getByText(
      new RegExp(
        `^Candidates can start until \\w{3},? ${String(COMING.day)} \\w{3}.*17:00\\.`,
      ),
    ),
  ).toBeVisible();
  const created = page.waitForRequest(
    (made) =>
      made.method() === "POST" &&
      new URL(made.url()).pathname === "/v1/examinations",
  );
  await page.getByRole("button", { name: words.submitCreate }).press("Enter");

  const body = (await created).postDataJSON() as Record<string, unknown>;
  expect(body["title"]).toBe(`${mark} Mars examination`);
  expect(body["opens_at"]).toBe(`${date}T08:00:00Z`);
  expect(new Date(String(body["closes_at"]))).toEqual(
    new Date(`${date}T10:00:00Z`),
  );
});
