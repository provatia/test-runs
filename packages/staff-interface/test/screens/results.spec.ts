import { expect } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { testCatEngineCredentials } from "@provatia/kernel-testing/cat-engine";
import type {
  CandidateRecord,
  DisclosedAccessCode,
} from "@provatia/platform-client";
import { enter, ESSAY, start } from "@provatia/platform-testing/candidates";
import { reach } from "@provatia/platform-testing/screen-check";
import {
  asStaff,
  importPackage,
} from "@provatia/platform-testing/staff-session";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  createDraft,
  DISPLAY_NAME,
  editedPackageFile,
  enrolledMember,
  givenOutcome,
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  markedPackage,
  markEssay,
  publishedExamination,
  registerMarked,
  signInAs,
  sitExamination,
  administratorTest as test,
  testTitled,
  toastOf,
  uniqueMark,
  untilCompleted,
} from "./support.ts";

/** The response to `MOONS` that the corrected item takes as the right one. */
const THREE_MOONS = { MOONS: { base: { identifier: "ChoiceC" } } } as const;

/**
 * An examination of the examination package marked `mark`, closed, of three
 * candidates: the first with a mark of 4 for the essay and a wrong answer to
 * `MOONS`, the second with nothing to mark, and the third, when
 * `isAwaiting`, with an essay and a file that await their mark.
 */
async function closedExamination(
  mark: string,
  publicUrl: string,
  {
    isAwaiting,
    issuesReports = false,
  }: { readonly isAwaiting: boolean; readonly issuesReports?: boolean },
): Promise<{
  readonly id: string;
  readonly title: string;
  readonly candidates: readonly CandidateRecord[];
}> {
  const { id, title, candidates, codes } = await publishedExamination(mark, 3, {
    score_reports: issuesReports,
  });
  const [first, second, third] = codes;
  await sitExamination(publicUrl, id, first, { ...THREE_MOONS, ...ESSAY });
  await markEssay(id);
  await sitExamination(publicUrl, id, second, {});
  if (isAwaiting) {
    await sitExamination(publicUrl, id, third, {
      ...ESSAY,
      DRAWING: new File(["orbits"], "orbits.png", { type: "image/png" }),
    });
  }
  await untilCompleted(id, isAwaiting ? 3 : 2);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  return { id, title, candidates };
}

/**
 * Waits until the examination `id` has issued `count` score reports, each of
 * which follows its release within a minute.
 */
async function untilReported(id: string, count: number): Promise<void> {
  await expect
    .poll(
      async () => {
        const { data } = await asStaff<{
          readonly data: readonly { readonly reports: readonly unknown[] }[];
        }>("GET", `/v1/examinations/${id}/results`);
        return data.flatMap(({ reports }) => reports).length;
      },
      { timeout: 60_000 },
    )
    .toBe(count);
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** What the results show of the test and of the answers to it. */
    const shown = [
      /\borbits\.png\b/,
      // What the items ask, and how one is marked.
      /^(Why is Mars red|How many moons does Mars have|Which .*)\?$/,
      /^(One|Two|Three)$/,
      /^(Give 5 for|Upload a drawing) .*$/,
      /^(Phobos|Deimos)$/,
      // The strings of the elements that show an item.
      /^(Choose a file|Pilih berkas|Chosen:|Terpilih:)$/,
      // The time spent.
      /^(\d+ (min|mnt) )?\d+ (sec|dtk)$/,
      /^(MOONS|LARGER|ESSAY|DRAWING|SCORE|RESPONSE|completionStatus)$/,
      /^(ChoiceC|completed|unknown|not_attempted|incomplete)$/,
      ESSAY.ESSAY.base.string,
    ];

    /**
     * platform/staff-interface/results#Parent who asks about a score
     * platform/staff-interface/results#Result without a file
     * platform/staff-interface/results#Held back result released
     */
    test("results are read, released for one candidate and then for one held back, exported, and followed to an attempt with the keyboard alone, each screen passing the screen check", async ({
      page,
      baseURL,
    }) => {
      const words = strings.results;
      const { id, title, candidates } = await closedExamination(
        await importMarkedPackage(),
        baseURL ?? "",
        { isAwaiting: true, issuesReports: true },
      );
      const [first, second, third] = candidates;
      const reason = "Someone else may have sat for them.";
      const hands = handsOn(page, strings, [...shown, reason]);
      const { heading, main, press, follow, type, confirm, check, expectSaid } =
        hands;
      const rowOf = (candidate: typeof first) =>
        hands.row(candidate?.reference ?? "");

      // What awaits a person stands under Now, whoever it is of.
      await page.goto("/examinations");
      await check();
      await page.getByRole("link", { name: title, exact: true }).click();
      await follow(words.title);
      await expect(heading).toHaveText(words.title);
      await expect(main).toContainText(words.readyCount(2));
      await expect(main).toContainText(words.notFinalCount(1));
      await expect(rowOf(first)).toContainText(words.scoreOf("4", "12"));
      await expect(rowOf(third)).toContainText(words.statuses.awaiting_marking);
      await check();

      // The second is released alone, which holds the first back.
      await press(strings.more);
      await press(words.releaseSome);
      await reach(
        page,
        main.getByRole("checkbox", { name: words.choose(first?.name ?? "") }),
      );
      await page.keyboard.press("Space");
      await press(words.release(1));
      await type(strings.withdrawals.reason, reason);
      await confirm(words.release(1));
      await expectSaid(words.releasedNow(1));
      await expect(rowOf(second)).toContainText(words.isReleased);
      await expect(rowOf(first)).not.toContainText(words.isReleased);
      await expect(rowOf(first)).toContainText(`${DISPLAY_NAME}${reason}`);
      await expect(main).toContainText(words.heldCount(1));
      await expect(
        main.getByRole("button", { name: words.release(1) }),
      ).toHaveCount(0);
      await check();

      // Then that one, which leaves the third out.
      await press(strings.more);
      await press(words.releaseSome);
      await press(words.chooseEveryone);
      await press(words.release(1));
      const asked = page.getByRole("alertdialog");
      await expect(asked).toContainText(words.releaseConsequences(1, 0));
      await expect(asked).toContainText(words.releasesHeld(1));
      await expect(toastOf(page)).toBeEmpty();
      await confirm(words.release(1));
      // The one released before is not counted again.
      await expectSaid(words.releasedNow(1));
      await expect(rowOf(first)).toContainText(words.isReleased);
      await expect(main).toContainText(words.releasedCount(2));
      // Nothing is left to release, so no button offers it.
      await expect(
        main.getByRole("button", { name: words.release(1) }),
      ).toHaveCount(0);
      await check();
      const downloaded = page.waitForEvent("download");
      await press(strings.more);
      await press(words.export);
      // Behind the title stands when they were asked for.
      expect((await downloaded).suggestedFilename()).toContain(
        `${words.exportFile} ${title} 20`,
      );
      const printed = page.waitForEvent("download");
      await press(strings.more);
      await press(words.downloadReports);
      expect((await printed).suggestedFilename()).toBe(
        `${words.reportsFile} ${title}.pdf`,
      );

      await untilReported(id, 2);
      await follow(first?.name ?? "");
      await expect(heading).toHaveText(first?.name ?? "");
      // Who gave the mark, and who released the result, each with the time.
      const history = main
        .getByRole("list", { name: words.history })
        .getByRole("listitem");
      await expect(history).toContainText([
        `${words.wasReleased}${DISPLAY_NAME}`,
        `${words.markedAs(words.scoreOf("4", "5"), strings.marking.question(3))}${DISPLAY_NAME}`,
        words.revisions.completion,
      ]);
      // Each question is a row with its answer and points, one never opened
      // too, and opens to the question as it was asked.
      const rowOfQuestion = (number: number) =>
        main.locator(".staff-setting", {
          hasText: strings.marking.question(number),
        });
      await expect(rowOfQuestion(2)).toContainText(words.neverOpened);
      await expect(rowOfQuestion(3)).toContainText(words.scoreOf("4", "5"));
      await hands.open(strings.marking.question(3));
      const essay = rowOfQuestion(3);
      await expect(essay).toContainText("Why is Mars red?");
      await expect(
        essay.getByRole("group", { name: "Why is Mars red?" }),
      ).toHaveText(ESSAY.ESSAY.base.string);
      await expect(
        page.getByText(strings.examinations.unscannedFiles),
      ).toHaveCount(0);
      // The item's key stands with what traces the score, which is closed.
      await expect(essay.getByText(words.key, { exact: true })).toBeHidden();
      await check();
      const report = page.waitForEvent("download");
      await press(words.downloadReport);
      expect((await report).suggestedFilename()).toMatch(/^[0-9A-Z]{16}\.pdf$/);

      // A file the candidate uploaded is saved under the name they gave it.
      await follow(title);
      await follow(third?.name ?? "");
      await hands.open(strings.marking.question(4));
      await expect(
        page
          .getByText(strings.examinations.unscannedFiles)
          .filter({ visible: true }),
      ).toHaveCount(1);
      const uploaded = page.waitForEvent("download");
      await press(words.saveFile("orbits.png"));
      expect((await uploaded).suggestedFilename()).toBe("orbits.png");
      await check();

      // The same is reached from the candidate.
      await page.goto(`/candidates/${first?.id ?? ""}`);
      await expect(hands.row(title)).toContainText(words.scoreOf("4", "12"));
      await follow(title);
      await expect(heading).toHaveText(first?.name ?? "");
    });

    /** platform/staff-interface/navigation#Only the results */
    test("who has the results role alone finds a closed examination, reads its marks, and releases its results with the keyboard alone, and is offered nothing that changes one, each screen passing the screen check", async ({
      page,
      baseURL,
    }) => {
      const words = strings.results;
      const { title, candidates } = await closedExamination(
        await importMarkedPackage(),
        baseURL ?? "",
        { isAwaiting: false },
      );
      const essay = strings.marking.question(3);
      await signInAs(page, baseURL ?? "", await enrolledMember("results"));
      const { heading, main, press, follow, open, confirm, check, expectSaid } =
        handsOn(page, strings, shown);
      const links = main.getByRole("link");

      await page.goto("/");
      await expect(heading).toHaveText(strings.areas.examinations);
      await expect(
        page.getByRole("navigation", { name: strings.shell.navigation }),
      ).toHaveCount(0);
      await check();
      await main.getByRole("link", { name: title, exact: true }).click();
      await expect(heading).toHaveText(title);
      // The way back, the next step, and the results in the list of the rest.
      await expect(links).toHaveText([
        strings.areas.examinations,
        strings.examinations.lookAndRelease,
        words.title,
      ]);
      await check();
      await follow(words.title);
      await press(strings.more);
      await expect(
        page.getByRole("button", { name: words.releaseSome }),
      ).toBeVisible();
      await expect(page.getByRole("link", { name: words.rescore })).toHaveCount(
        0,
      );
      await page.keyboard.press("Escape");
      await press(words.release(2));
      await confirm(words.release(2));
      await expectSaid(words.releasedNow(2));
      await check();
      await follow(candidates[0]?.name ?? "");
      await open(essay);
      await expect(
        main
          .getByRole("table", { name: words.marksOf(essay) })
          .getByRole("row")
          .nth(1),
      ).toContainText("4");
      await expect(
        main.getByRole("link", { name: words.correctionOf(essay) }),
      ).toHaveCount(0);
      await check();
    });

    /** platform/staff-interface/results#Parent who asks who decided */
    test("a score is corrected beside the marks it came from with the keyboard alone, each screen passing the screen check", async ({
      page,
      baseURL,
    }) => {
      const words = strings.results;
      const { id, candidates } = await closedExamination(
        await importMarkedPackage(),
        baseURL ?? "",
        { isAwaiting: false },
      );
      const name = candidates[0]?.name ?? "";
      const essay = strings.marking.question(3);
      const reason = "Appeal 2027-014 upheld:\nthe dust is named.";
      const { heading, main, press, follow, open, type, check, expectSaid } =
        handsOn(page, strings, [...shown, reason]);
      const marks = main
        .getByRole("table", { name: words.marksOf(essay) })
        .getByRole("row")
        .filter({ hasText: DISPLAY_NAME });
      const errors = page.locator(".provatia-field-error");

      await page.goto(`/examinations/${id}/results`);
      await follow(name);
      await expect(heading).toHaveText(name);
      await open(essay);
      await expect(marks).toHaveCount(1);
      await expect(marks).toContainText(`${DISPLAY_NAME}4`);
      await check();
      await follow(words.correctionOf(essay));
      await expect(heading).toHaveText(words.correctionOf(essay));
      await expect(heading).toBeFocused();
      await press(words.correct);
      // The value is compared with the item's range once there is a reason.
      await expect(errors).toHaveText([words.correctionRules["/reason"]]);
      await check();

      // The score it has already corrects nothing.
      await type(words.correctedValue, "4");
      await type(words.reason, "Appeal 2027-014 upheld:");
      await page.keyboard.press("Enter");
      await page.keyboard.type("the dust is named.");
      await press(words.correct);
      await expect(errors).toHaveText([words.correctionRules["/value"]]);
      await type(words.correctedValue, "5");
      await page.keyboard.press("Enter");

      // The result has the score, and the marks stay.
      await expect(heading).toHaveText(name);
      await expectSaid(words.corrected);
      await expect(
        main.getByRole("list", { name: words.history }).getByRole("listitem"),
      ).toContainText([
        `${words.correctedTo(words.scoreOf("5", "5"), essay, "4")}${DISPLAY_NAME}${reason}`,
        `${words.markedAs(words.scoreOf("4", "5"), essay)}${DISPLAY_NAME}`,
        words.revisions.completion,
      ]);
      await expect(
        main.getByRole("list", { name: words.candidateReads }),
      ).toContainText(words.scoreOf("5", "12"));
      await open(essay);
      await expect(marks).toHaveCount(1);
      await expect(marks).toContainText(`${DISPLAY_NAME}4`);
      await expect(
        main
          .getByRole("table", { name: words.correctionsOf(essay) })
          .getByRole("row")
          .nth(1),
      ).toContainText(`${DISPLAY_NAME}${words.scoreOf("5", "5")}${reason}`);
      await check();
    });

    test("an examination is rescored with a corrected item, and then with its points for everyone, with the keyboard alone, each screen passing the screen check", async ({
      page,
      baseURL,
    }) => {
      const { results: words, used } = strings;
      const inMoons = { path: "items/moons.xml" };
      // An item that does not say what it is worth gives nobody its points.
      const worthOne = {
        ...inMoons,
        from: 'identifier="SCORE"',
        to: '$& normal-maximum="1"',
      };
      const mark = await importMarkedPackage([worthOne]);
      const { id, title, candidates } = await closedExamination(
        mark,
        baseURL ?? "",
        { isAwaiting: false },
      );
      const [first, second] = candidates;
      const moons = `${mark} Moons of Mars`;
      const corrected = markedPackage(mark, [
        worthOne,
        {
          ...inMoons,
          from: "<qti-value>ChoiceB</qti-value>",
          to: "<qti-value>ChoiceC</qti-value>",
        },
      ]);
      await importPackage(new Uint8Array(corrected.buffer));
      const reason = "Two moons have names, and one has none.";
      const why = "Mars has two moons, and not one.";
      const hands = handsOn(page, strings, [...shown, reason, why]);
      const { heading, main, press, follow, type, confirm, check, expectSaid } =
        hands;
      const history = main.getByRole("list", { name: words.history });

      await page.goto(`/examinations/${id}/results`);
      await press(strings.more);
      await follow(words.rescore);
      await expect(heading).toHaveText(words.rescore);
      await expect(main.getByRole("listitem")).toHaveCount(1);
      await expect(main.getByRole("listitem")).toContainText(
        words.correctedQuestion,
      );
      await check();
      await press(words.rescoreWith(moons));
      await type(words.reason, why);
      await check();
      await press(words.rescore);

      // The examination names the version, and the score follows.
      await expect(heading).toHaveText(words.title);
      const inPlace = main.getByRole("link", { name: moons });
      await expect(inPlace).toBeVisible();
      const [question = ""] =
        (await inPlace.getAttribute("href"))?.split("/versions/") ?? [];
      const row = hands.row(first?.reference ?? "");
      await expect(row).toContainText(words.scoreOf("5", "12"));
      await check();
      await follow(first?.name ?? "");
      await expect(history).toContainText(
        `${words.revisions.rescored}${DISPLAY_NAME}${why}${words.versionInPlace(
          words.questionTitled(strings.marking.question(1), moons),
          2,
          1,
        )}`,
      );

      // What the results are scored with is offered no more.
      await page.goto(`/examinations/${id}/results/rescoring`);
      await expect(main).toContainText(words.noCorrection);
      await check();

      // Who answered nothing has the points too, and their result says why.
      await page.goto(question);
      await press(used.annulOf(title));
      await type(used.annulment.reason, reason);
      await confirm(used.annulment.give(2, 1));
      await expectSaid(used.annulment.done(title));
      await expect(hands.row(title)).toContainText(used.annulled);
      await check();
      await page.goto(`/examinations/${id}/results`);
      await expect(hands.row(second?.reference ?? "")).toContainText(
        words.scoreOf("1", "12"),
      );
      await follow(second?.name ?? "");
      await expect(history).toContainText(
        `${words.annulledQuestion(strings.marking.question(1))}${DISPLAY_NAME}${reason}`,
      );
      await check();
    });
  });
}

/** platform/staff-interface/accessibility#Results on a phone */
test("the results of an examination on a page 320 CSS pixels wide show each candidate with their score, and nothing scrolls sideways", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.results;
  const { id, candidates } = await closedExamination(
    await importMarkedPackage(),
    baseURL ?? "",
    { isAwaiting: false },
  );
  const [first] = candidates;
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto(`/examinations/${id}/results`);
  const row = page
    .getByRole("listitem")
    .filter({ hasText: first?.reference ?? "" });
  await expect(row).toContainText(first?.name ?? "");

  const score = await row
    .getByText(words.score(words.scoreOf("4", "12")))
    .boundingBox();
  expect(score).not.toBeNull();
  expect(score?.x ?? -1).toBeGreaterThanOrEqual(0);
  expect((score?.x ?? 320) + (score?.width ?? 0)).toBeLessThanOrEqual(320);
  expect(await layoutFailures(page)).toEqual([]);
  // Nor is a part of the page cut off behind a scroll of its own.
  expect(
    await page
      .locator("main *")
      .evaluateAll((elements: Element[]): string[] =>
        elements
          .filter(
            (element) =>
              element.scrollWidth > element.clientWidth + 1 &&
              getComputedStyle(element).overflowX !== "visible" &&
              !element.matches(".provatia-visually-hidden"),
          )
          .map((element) => element.outerHTML),
      ),
  ).toEqual([]);
});

/**
 * The staff member who may release results computes the cohort scores of a
 * closed examination again from their screen, once the last computation
 * has ended.
 */
test("cohort scores are computed again from their screen", async ({ page }) => {
  const words = EXAMINATIONS.results.cohort;
  const mark = await importMarkedPackage([givenOutcome("PU_STD")]);
  const { id } = await publishedExamination(mark, 1, {
    cohort_scores: [
      {
        method: "standardised",
        source: "SCORE",
        mean: 500,
        standard_deviation: 100,
        target: "PU_STD",
      },
    ],
  });
  await asStaff("POST", `/v1/examinations/${id}/close`);
  await page.goto(`/examinations/${id}/cohort-scores`);
  const again = page.getByRole("button", { name: words.computeAgain });
  // The first computation ends within the 60 seconds of
  // platform/cohort-scoring#When cohort scores are computed.
  await expect(again).toBeEnabled({ timeout: 60_000 });

  await again.press("Enter");

  await expect(toastOf(page)).toContainText(words.asked);
});

test("a key that the answers put in doubt is said to be right beside the results", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.results.keysToCheck;
  const scored =
    '<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"';
  const mark = await importMarkedPackage([
    {
      path: "items/moons.xml",
      from: scored,
      to: `${scored} normal-maximum="1"`,
    },
  ]);
  // As few as say something of a key, each with a wrong answer.
  const { id, codes } = await publishedExamination(mark, 30);
  await Promise.all(
    codes.map((code) => sitExamination(baseURL ?? "", id, code, THREE_MOONS)),
  );
  await untilCompleted(id, 30);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  await page.goto(`/examinations/${id}/results`);
  const question = page.getByRole("button", { name: words.isRight });
  await expect(question).toBeVisible({ timeout: 30_000 });

  await question.press("Enter");
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: words.isRight })
    .press("Enter");

  await expect(toastOf(page)).toContainText(
    words.confirmed(`${mark} Moons of Mars`),
  );
  await expect(question).toHaveCount(0);
});

/** platform/staff-interface/results#Candidate cleared of misconduct */
test("a candidate whose attempt was ended for misconduct is cleared on their result", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.withdrawals["termination-lifting"];
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  const [code] = codes;
  const entry = `/v1/examinations/${id}/entries/${code?.entry ?? ""}`;
  const token = await enter(baseURL ?? "", code?.access_code ?? "");
  await asStaff("POST", `${entry}/admission`);
  await start(baseURL ?? "", token);
  await asStaff("POST", `${entry}/termination`, { reason: "Telephone found" });
  await untilCompleted(id, 1);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  const name = code?.name ?? "";
  const clear = words.heading(name);
  await page.goto(`/examinations/${id}/results`);
  await page.getByRole("link", { name }).press("Enter");
  await page.getByRole("link", { name: clear }).press("Enter");

  await page
    .getByRole("textbox", { name: EXAMINATIONS.withdrawals.reason })
    .fill("The telephone was the invigilator's own");
  await page.getByRole("button", { name: clear }).press("Enter");

  await expect(toastOf(page)).toContainText(words.done(name));
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(name);
  await expect(page.getByRole("link", { name: clear })).toHaveCount(0);
});

/** platform/staff-interface/results#Ability the CAT engine left out */
test("a score the CAT engine left out is named on the result, and given or changed there", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.results;
  const mark = uniqueMark();
  await importPackage(
    new Uint8Array(
      editedPackageFile("adaptive", [
        {
          path: "test.xml",
          from: '<qti-outcome-declaration identifier="THETA" cardinality="single" base-type="float" external-scored="externalMachine"/>',
          to: '<qti-outcome-declaration identifier="THETA" cardinality="single" base-type="float" external-scored="externalMachine" interpretation="Ability" normal-minimum="-4" normal-maximum="4"/>',
        },
        {
          path: "test.xml",
          from: 'title="Adaptive planets"',
          to: `title="Adaptive planets ${mark}"`,
        },
        {
          path: "test.xml",
          from: 'identifier="adaptive-planets"',
          to: `identifier="adaptive-planets-${mark}"`,
        },
        {
          path: "cat/S1.json",
          from: /"outcomes": \[[^]*?\n {2}\]/g,
          to: '"outcomes": []',
        },
        { path: "cat/S1.json", from: '"held": true', to: '"held": false' },
      ]).buffer,
    ),
  );
  const [candidate] = await registerMarked(mark, 1);
  const { id } = await createDraft(
    await testTitled(`Adaptive planets ${mark}`),
  );
  const path = `/v1/examinations/${id}`;
  await asStaff("POST", `${path}/entries`, {
    candidate_records: [candidate?.id],
  });
  await asStaff("POST", `${path}/publication`, {
    cat_engine_credentials: [testCatEngineCredentials()],
  });
  const { data: codes } = await asStaff<{
    readonly data: readonly DisclosedAccessCode[];
  }>("GET", `${path}/access-codes`);
  const token = await enter(baseURL ?? "", codes[0]?.access_code ?? "");
  await asStaff("POST", `${path}/entries/${codes[0]?.entry ?? ""}/admission`);
  // The close ends the attempt before the engine reports an ability.
  await start(baseURL ?? "", token);
  await asStaff("POST", `${path}/close`);
  await untilCompleted(id, 1);

  await page.goto(`/examinations/${id}/results`);
  await expect(page.getByRole("main")).toContainText(
    words.statuses.awaiting_outcome,
  );
  await page.getByRole("link", { name: candidate?.name ?? "" }).press("Enter");
  await expect(
    page.getByRole("heading", { name: words.engine.heading }),
  ).toBeVisible();
  const ability = page.getByRole("textbox", { name: "Ability" });
  const give = page.getByRole("button", {
    name: words.engine.giveOf("Ability"),
  });
  await ability.fill("5");
  await give.press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveText([
    words.engine.rule(false, "-4", "4"),
  ]);
  await ability.fill("0.7");
  await give.press("Enter");
  await expect(toastOf(page)).toContainText(words.engine.isGiven("Ability"));
  await expect(
    page.getByRole("heading", { name: words.engine.heading }),
  ).toHaveCount(0);
  // One given wrongly is put right, or taken out.
  await page.getByText(words.engine.change).press("Enter");
  await page
    .getByRole("button", { name: words.engine.leaveOutOf("Ability") })
    .press("Enter");
  const asked = page.getByRole("alertdialog");
  await expect(asked).toContainText(words.engine.leaveOutConsequences);
  await asked
    .getByRole("button", { name: words.engine.leaveOut })
    .press("Enter");
  await expect(toastOf(page)).toContainText(words.engine.isLeftOut("Ability"));
});
