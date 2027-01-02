import { expect, type Page } from "@playwright/test";
import type {
  CandidateRecord,
  IssuedCredential,
  MarkingProgress,
  ResultsOfEntry,
  TakenResponse,
} from "@provatia/platform-client";
import { ESSAY } from "@provatia/platform-testing/candidates";
import { reach, shownStrings } from "@provatia/platform-testing/screen-check";
import {
  asCredential,
  asStaff,
} from "@provatia/platform-testing/staff-session";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  administratorTest,
  enrolledMember,
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  markedDraft,
  published,
  publishedExamination,
  registerMarked,
  signInAs,
  sitExamination,
  test,
  toastOf,
} from "./support.ts";

/** The number of each question that markers mark, in the test. */
const NUMBERS = { ESSAY: 3, DRAWING: 4 } as const;

/** What the first of the two markers of the essay to adjudicate noted. */
const FIRST_COMMENT = "Names rust alone.\nNothing of its dust.";

/** An examination whose responses two markers mark. */
interface ExaminationToMark {
  readonly id: string;
  readonly title: string;
  readonly candidates: readonly CandidateRecord[];
  /** The name of the file the second candidate uploaded, after their own. */
  readonly fileName: string;
}

/**
 * An examination marked by two markers, with two candidates: the essay of
 * the first awaits adjudication, marked 2 and 5, and the essay of the
 * second and the file they uploaded, named after them, await a first mark.
 */
async function examinationToMark(
  publicUrl: string,
): Promise<ExaminationToMark> {
  const { id, title, candidates, codes } = await publishedExamination(
    await importMarkedPackage(),
    2,
    { marking: { markers: 2, tolerance: 1, resolution: "higher" } },
  );
  const path = `/v1/examinations/${id}`;
  const itemsToMark = async () => {
    const { items } = await asStaff<MarkingProgress>(
      "GET",
      `${path}/marking-progress`,
    );
    return items.map(
      ({ item, responses }) =>
        `${item} ${String(responses.awaiting_first_mark)}`,
    );
  };

  await sitExamination(publicUrl, id, codes[0], ESSAY);
  await expect.poll(itemsToMark).toContain("ESSAY 1");
  for (const mark of [
    { values: { SCORE: 2 }, comment: FIRST_COMMENT },
    { values: { SCORE: 5 } },
  ]) {
    const { secret } = await asStaff<IssuedCredential>(
      "POST",
      "/v1/platform-credentials",
      { name: "Moderation", scopes: ["marks:write"] },
    );
    const taken = await asCredential<TakenResponse>(
      secret ?? "",
      "POST",
      `${path}/items/ESSAY/next-response`,
    );
    await asCredential(
      secret ?? "",
      "POST",
      `/v1/responses/${taken.id}/marks`,
      mark,
    );
  }
  const fileName = `${codes[1]?.name ?? ""}.png`;
  await sitExamination(publicUrl, id, codes[1], {
    ...ESSAY,
    DRAWING: new File(["orbits"], fileName, { type: "image/png" }),
  });
  await expect.poll(itemsToMark).toEqual(["ESSAY 1", "DRAWING 1"]);
  return { id, title, candidates, fileName };
}

/** The identifier of the response whose screen `page` shows. */
function shownResponse(page: Page): string {
  return new URL(page.url()).pathname.split("/").at(-1) ?? "";
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/results#Uploaded drawing marked */
    test("a marker marks a file, leaves an essay and takes it again, and decides between two marks with the keyboard alone, each screen passing the screen check", async ({
      page,
      baseURL,
    }) => {
      const words = strings.marking;
      const { title } = await examinationToMark(baseURL ?? "");
      await signInAs(page, baseURL ?? "", await enrolledMember("marker"));
      const hands = handsOn(page, strings, [
        // What the items and the candidates' answers say.
        "DRAWING",
        /^Why is Mars red\?$/,
        /^Give 5 for .*$/,
        /^Upload a drawing .*$/,
        ESSAY.ESSAY.base.string,
        FIRST_COMMENT,
        // The strings of the elements that show an item.
        /^(Choose a file|Pilih berkas)$/,
      ]);
      const { heading, main, press, check, expectSaid } = hands;
      const rowOf = (item: keyof typeof NUMBERS) =>
        page
          .getByRole("list", { name: words.items, exact: true })
          .getByRole("listitem")
          .filter({ hasText: words.question(NUMBERS[item]) });
      const take = (
        item: keyof typeof NUMBERS,
        purpose: "mark" | "adjudication",
      ) =>
        press(
          words.ofItem(words.takes[purpose], words.question(NUMBERS[item])),
        );
      const error = page.locator(".provatia-field-error");

      // A marker who does nothing else begins with what is to be marked.
      await page.goto("/");
      await expect(heading).toHaveText(words.title);
      await expect(
        page.getByRole("navigation", { name: strings.shell.navigation }),
      ).toHaveCount(0);
      await expect(hands.row(title)).toContainText(
        strings.examinations.toMark(3),
      );
      await check();
      await hands.follow(title);
      await expect(heading).toHaveText(title);
      await expect(heading).toBeFocused();
      await expect(rowOf("ESSAY")).toContainText(words.left(1));
      await expect(rowOf("ESSAY")).toContainText(words.toDecide(1));
      await expect(rowOf("DRAWING")).toContainText(words.left(1));
      await check();

      // The file is saved under a name of the platform's, and marked.
      await take("DRAWING", "mark");
      await expect(heading).toHaveText(words.question(NUMBERS.DRAWING));
      await expect(page.getByText(/^Upload a drawing/)).toBeVisible();
      await check();
      const drawing = shownResponse(page);
      await expect(
        page.getByText(strings.examinations.unscannedFiles),
      ).toBeVisible();
      const downloaded = page.waitForEvent("download");
      await press(words.saveFile("1", ".png"));
      expect((await downloaded).suggestedFilename()).toBe(`${drawing}-1.png`);
      await press(words.record);
      await expect(error).toHaveText([words.typedValueRule]);
      await check();
      // The refused field has the focus.
      await page.keyboard.type("3,5");
      await hands.open(words.comment);
      await hands.type(words.comment, "Both orbits,");
      await page.keyboard.press("Enter");
      await page.keyboard.type("one of them too wide.");
      await press(words.recordMark("3,5"));
      await expectSaid(words.recorded("3,5"));
      // It is left to another marker, whose mark is the second.
      await expect(heading).toHaveText(title);
      await expect(rowOf("DRAWING")).toContainText(words.awaitingOthers(1));
      const recorded = await asStaff("GET", `/v1/responses/${drawing}/marks`);
      expect(recorded).toMatchObject({
        state: "awaiting_second",
        marks: [
          {
            values: { SCORE: 3.5 },
            comment: "Both orbits,\none of them too wide.",
          },
        ],
      });
      await check();

      // A returned response is the next marker's to take, and stays with
      // the marker who took it when the page is loaded again.
      await take("ESSAY", "mark");
      await expect(heading).toHaveText(words.question(NUMBERS.ESSAY));
      const essay = shownResponse(page);
      const address = page.url();
      await press(words.return);
      await expectSaid(words.returned);
      await expect(heading).toHaveText(title);
      await page.goto(address);
      await expect(page.getByText(words.notReserved)).toBeVisible();
      await check();
      await hands.follow(words.title);
      await take("ESSAY", "mark");
      const question = page.locator("provatia-item");
      await expect(question).toContainText("Why is Mars red?");
      expect(shownResponse(page)).toBe(essay);
      await page.reload();
      await expect(question).toContainText("Why is Mars red?");
      await check();
      await press("4", main);
      await press(words.recordMark("4"));
      await expectSaid(words.recorded("4"));
      await expect(heading).toHaveText(title);

      await take("ESSAY", "adjudication");
      await expect(page.getByText(words.marks)).toBeVisible();
      const marks = main.getByRole("definition");
      const { scoreOf } = strings.results;
      await expect(marks).toHaveText([
        scoreOf("2", "5"),
        FIRST_COMMENT,
        scoreOf("5", "5"),
      ]);
      await check();
      const adjudicated = shownResponse(page);
      await press("3", main);
      await press(words.recordMark("3"));
      await expectSaid(words.recorded("3"));
      const settled = await asStaff(
        "GET",
        `/v1/responses/${adjudicated}/marks`,
      );
      expect(settled).toMatchObject({
        state: "settled",
        marks: [
          { values: { SCORE: 2 } },
          { values: { SCORE: 5 } },
          { values: { SCORE: 3 } },
        ],
      });
      await expect(rowOf("ESSAY")).toContainText(words.marked(1));
    });

    /**
     * platform/staff-interface/results#Wrong key seen on the next answer
     * platform/staff-interface/results#Three answers back
     * platform/staff-interface/results#Wrong key on the last answer
     */
    test("a marker changes the mark they see they gave last, looks three marks back, and changes that of the last answer, with the keyboard alone", async ({
      page,
      baseURL,
    }) => {
      const words = strings.marking;
      const publicUrl = baseURL ?? "";
      const { id, title, codes } = await publishedExamination(
        await importMarkedPackage(),
        4,
      );
      for (const code of codes) {
        await sitExamination(publicUrl, id, code, ESSAY);
      }
      await signInAs(page, publicUrl, await enrolledMember("marker"));
      const hands = handsOn(page, strings, [
        /^Why is Mars red\?$/,
        /^Give 5 for .*$/,
        ESSAY.ESSAY.base.string,
      ]);
      const { heading, check, expectSaid, follow } = hands;
      const question = words.question(NUMBERS.ESSAY);
      const button = (label: string) =>
        page.getByRole("button", { name: label, exact: true });
      /** Gives the mark `key` to a response, of which `left` are left. */
      const mark = async (key: string, left: number) => {
        await expect(button(words.record)).toBeVisible();
        await expect(page.getByText(words.left(left))).toBeVisible();
        await page.keyboard.press(key);
        await expect(button(words.recordMark(key))).toBeVisible();
        await page.keyboard.press("Enter");
        await expectSaid(words.recorded(key));
      };

      await page.goto(`/examinations/${id}/marking`);
      await hands.press(words.ofItem(words.takes.mark, question));
      await mark("5", 4);
      await mark("2", 3);
      await mark("3", 2);

      // The next response is there, and says what was given last.
      await expect(page.getByText(words.lastMark("3"))).toBeVisible();
      const held = shownResponse(page);
      await follow(words.change);
      await expect(page.getByText(words.markBefore("2"))).toBeVisible();
      await expect(heading).toBeFocused();
      const wrong = shownResponse(page);
      expect(wrong).not.toBe(held);
      await expect(button(words.keepMark("3"))).toBeVisible();
      await check();
      await page.keyboard.press("4");
      await expect(button(words.changeMark("3", "4"))).toBeVisible();
      await check();
      await page.keyboard.press("Enter");
      await expectSaid(words.recorded("4"));
      await expect(page.getByText(words.lastMark("4"))).toBeVisible();
      expect(shownResponse(page)).toBe(held);
      const changed = await asStaff("GET", `/v1/responses/${wrong}/marks`);
      expect(changed).toMatchObject({
        state: "settled",
        marks: [{ values: { SCORE: 3 } }, { values: { SCORE: 4 } }],
      });

      for (const before of ["2", "5"]) {
        await follow(words.change);
        await expect(page.getByText(words.markBefore(before))).toBeVisible();
      }
      await follow(words.change);
      await expect(button(words.keepMark("5"))).toBeVisible();
      await expect(page.getByRole("link", { name: words.change })).toHaveCount(
        0,
      );
      await hands.press(words.keepMark("5"));
      await expect(page.getByText(words.lastMark("4"))).toBeVisible();
      expect(shownResponse(page)).toBe(held);

      await mark("3", 1);
      await expect(heading).toHaveText(title);
      const given = page
        .getByRole("list", { name: words.ownMarks.title })
        .getByRole("listitem");
      await expect(given).toHaveCount(4);
      await expect(given.first()).toContainText(question);
      await expect(given.first()).toHaveText(/3$/);
      await check();
      await page.goto("/examinations");
      await expect(
        page.getByRole("list", { name: words.marksGiven.title }),
      ).toContainText(title);
      await check();
      await follow(title);
      await expect(heading).toHaveText(title);
      const last = given.first().getByRole("link");
      await reach(page, last);
      await page.keyboard.press("Enter");
      await expect(button(words.keepMark("3"))).toBeVisible();
      expect(shownResponse(page)).toBe(held);
      await page.keyboard.press("4");
      await expect(button(words.changeMark("3", "4"))).toBeVisible();
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(title);
      await expect(given.first()).toHaveText(/4$/);
    });

    /**
     * platform/staff-interface/results#Marker chosen before the examination
     * platform/staff-interface/results#Chosen marker who can no longer mark
     */
    administratorTest(
      "an administrator chooses who marks a draft with the keyboard alone, reads that nobody chosen can mark any more, and nobody else is given its answers",
      async ({ page, baseURL }) => {
        const words = strings.markers;
        const publicUrl = baseURL ?? "";
        const mark = await importMarkedPackage();
        const [dewi, rudi] = [`Dewi ${mark}`, `Rudi ${mark}`];
        const draft = await markedDraft(mark);
        const chosen = await enrolledMember("marker", dewi);
        const other = await enrolledMember("marker", rudi);
        const hands = handsOn(page, strings, [draft.title]);
        const { heading, check, expectSaid, follow } = hands;

        await page.goto(`/examinations/${draft.id}/settings`);
        await expect(page.getByText(words.everyMarker)).toBeVisible();
        await follow(words.choose);
        await expect(heading).toHaveText(words.title);
        await check();
        const box = page.getByRole("checkbox", { name: dewi });
        await reach(page, box);
        await page.keyboard.press(" ");
        await hands.press(strings.save);
        await expectSaid(strings.saved);
        await page.goBack();
        await expect(page.getByText(words.markedBy(dewi))).toBeVisible();

        const { id, title, codes } = await published(
          draft,
          await registerMarked(mark, 1),
        );
        await sitExamination(publicUrl, id, codes[0], ESSAY);
        await asStaff("POST", `/v1/staff-members/${chosen.id}/deactivation`);
        await page.goto(`/examinations/${id}/marking`);
        await expect(page.getByText(strings.marking.left(1))).toBeVisible();
        await follow(words.choose);
        await expect(page.getByText(words.nobodyCan)).toBeVisible();
        await expect(box).toBeChecked();
        await expect(box).toHaveAccessibleDescription(
          `${words.cannot} ${words.marksStay}`,
        );
        await check();

        await signInAs(page, publicUrl, other);
        const listed = page.waitForResponse(/\/v1\/examinations-to-mark/);
        await page.goto("/examinations");
        expect(await (await listed).text()).not.toContain(title);
        await page.goto(`/examinations/${id}/marking`);
        await expect(
          page.getByText(strings.problems.not_assigned),
        ).toBeVisible();
      },
    );
  });
}

/** platform/staff-interface/results#Marks by keys */
test("the list follows the responses handed in, a digit gives the mark and Enter records it, the next response opens, and neither key acts while a comment is typed or once the keys are off", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.marking;
  const publicUrl = baseURL ?? "";
  const { id, title, codes } = await publishedExamination(
    await importMarkedPackage(),
    3,
  );
  await signInAs(page, publicUrl, await enrolledMember("marker"));
  await page.goto("/examinations");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(words.title);
  for (const code of codes) {
    await sitExamination(publicUrl, id, code, ESSAY);
  }
  // The list follows what candidates hand in, without a reload.
  await expect(
    page.getByRole("listitem").filter({ hasText: title }),
  ).toContainText(EXAMINATIONS.examinations.toMark(3));
  // The only question to mark is opened without a list between.
  await page
    .getByRole("button", {
      name: EXAMINATIONS.examinations.ofExamination(
        EXAMINATIONS.examinations.mark,
        title,
      ),
    })
    .click();
  const essay = page.getByRole("group", { name: "Why is Mars red?" });
  await expect(essay).toBeVisible();
  const first = shownResponse(page);
  await expect(page.getByText(words.left(3))).toBeVisible();
  await expect(page.getByText(words.keysOn)).toBeVisible();

  // What is typed in a comment is text.
  await page.locator("summary", { hasText: words.comment }).click();
  const comment = page.getByRole("textbox", { name: words.comment });
  await comment.fill("Names ");
  await comment.press("4");
  await comment.press("Enter");
  await expect(comment).toHaveValue("Names 4\n");
  await expect(page.getByRole("button", { name: words.record })).toBeVisible();

  // Outside a field, the same keys mark.
  await page.getByRole("heading", { level: 1 }).click();
  await page.keyboard.press("4");
  await expect(
    page.getByRole("button", { name: "4", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("5");
  await expect(
    page.getByRole("button", { name: words.recordMark("5") }),
  ).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(toastOf(page)).toContainText(words.recorded("5"));
  await expect(page.getByText(words.left(2))).toBeVisible();
  expect(shownResponse(page)).not.toBe(first);

  // Whoever turns the keys off keeps the buttons.
  await page.getByRole("button", { name: words.turnKeysOff }).click();
  await expect(page.getByText(words.keysOn)).toBeHidden();
  await page.getByRole("heading", { level: 1 }).click();
  await page.keyboard.press("3");
  await expect(page.getByRole("button", { name: words.record })).toBeVisible();
  await page.getByRole("button", { name: "2", exact: true }).click();
  // The button that records has the focus, for the hand on the keyboard.
  await expect(
    page.getByRole("button", { name: words.recordMark("2") }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(toastOf(page)).toContainText(words.recorded("2"));
  await expect(page.getByText(words.left(1))).toBeVisible();
  await expect(
    page.getByRole("button", { name: words.turnKeysOn }),
  ).toBeVisible();
});

test("no marking screen names a candidate, their entry, their attempt, or a file as they named it, nor does an answer the browser is given", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.marking;
  const { id, title, candidates, fileName } = await examinationToMark(
    baseURL ?? "",
  );
  await signInAs(page, baseURL ?? "", await enrolledMember("marker"));
  const { data: results } = await asStaff<{
    readonly data: readonly ResultsOfEntry[];
  }>("GET", `/v1/examinations/${id}/results`);
  const named = [
    fileName,
    ...results.flatMap(({ entry, attempts }) => [
      entry,
      ...attempts.map(({ attempt }) => attempt),
    ]),
    ...candidates.flatMap((candidate) => [
      candidate.id,
      candidate.name,
      candidate.reference,
    ]),
  ];
  // Two candidates of three names each, with an entry and an attempt, and
  // the file.
  expect(new Set(named).size).toBe(11);
  const answers: Promise<string>[] = [];
  page.on("response", (response) => {
    if (new URL(response.url()).pathname.startsWith("/v1/")) {
      answers.push(
        Promise.all([
          response.text().catch(() => ""),
          response.allHeaders(),
        ]).then((parts) => JSON.stringify(parts)),
      );
    }
  });
  const heading = page.getByRole("heading", { level: 1 });
  /** Waits for the screen titled `shown`, and checks it names no one. */
  const check = async (shown: string) => {
    await expect(heading).toHaveText(shown);
    const held = [
      ...(await shownStrings(page)),
      await page.content(),
      page.url(),
    ].join("\n");
    expect(named.filter((name) => held.includes(name))).toEqual([]);
  };
  const take = (item: keyof typeof NUMBERS, purpose: "mark" | "adjudication") =>
    page
      .getByRole("button", {
        name: words.ofItem(words.takes[purpose], words.question(NUMBERS[item])),
      })
      .click();

  await page.goto("/");
  await expect(page.getByRole("link", { name: title })).toBeVisible();
  await check(words.title);
  await page.getByRole("link", { name: title }).click();
  await check(title);

  await take("DRAWING", "mark");
  await expect(page.getByText(/^Upload a drawing/)).toBeVisible();
  await check(words.question(NUMBERS.DRAWING));
  const downloaded = page.waitForEvent("download");
  await page.getByRole("button", { name: words.saveFile("1", ".png") }).click();
  expect(named).not.toContain((await downloaded).suggestedFilename());
  await page.getByRole("textbox", { name: words.anotherMark }).fill("3.5");
  await page.getByRole("button", { name: words.recordMark("3.5") }).click();
  await expect(toastOf(page)).toContainText(words.recorded("3.5"));
  await check(title);

  await take("ESSAY", "adjudication");
  const answer = page.getByRole("group", { name: "Why is Mars red?" });
  await expect(answer).toHaveText(ESSAY.ESSAY.base.string);
  await check(words.question(NUMBERS.ESSAY));
  await page.getByRole("button", { name: "4", exact: true }).click();
  await page.getByRole("button", { name: words.recordMark("4") }).click();
  await expect(toastOf(page)).toContainText(words.recorded("4"));
  await check(title);

  const given = (await Promise.all(answers)).join("\n");
  expect(given).toContain(ESSAY.ESSAY.base.string);
  expect(named.filter((name) => given.includes(name))).toEqual([]);
});
