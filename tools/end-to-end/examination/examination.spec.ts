import { type Browser, expect, type Page, test } from "@playwright/test";
import { createAdministrator } from "@provatia/platform-testing/platform";
import {
  type ApiRequest,
  reach,
  recordApiRequests,
  requestsOutsideCandidateEndpoints,
  undescribedRequests,
} from "@provatia/platform-testing/screen-check";
import { endTest } from "@provatia/player-testing/end-test";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as ITEM_BANK } from "@provatia/staff-interface/strings/item-bank";
import { ENGLISH as QUESTION } from "@provatia/staff-interface/strings/question";

import {
  answerMoons,
  checkDevice,
  enterCode,
  expectPage,
  expectPassed,
  expectResult,
  startAttempt,
  takeBreak,
  writeEssayAndEnd,
} from "../steps/candidate.ts";
import {
  admit,
  blankOf,
  chooseResults,
  closeExamination,
  correctEssay,
  createExamination,
  ESSAY,
  importCandidates,
  joinStaff,
  markEssays,
  observeBreak,
  openMarking,
  openNow,
  prepareTest,
  publish,
  readBreak,
  recordIncident,
  releaseChosen,
  releaseHeld,
  releaseOthers,
  signInStaff,
  stateAccessNeeds,
} from "../steps/staff.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };

/** Why the right answer of the first question is right. */
const EXPLANATION = "Rust in its dust gives Mars its colour.";

/** The essay of each, and the marks it is given. */
const ESSAYS = {
  ani: { text: "Iron oxide in its dust.", marks: [5, 4] },
  budi: { text: "It is rusty.", marks: [3, 3] },
  citra: { text: "Its volcanoes glow.", marks: [0, 3] },
} as const;

/** The marks the first or the second marker gives, by the essay's text. */
function marksOf(marker: 0 | 1): ReadonlyMap<string, number> {
  return new Map(
    Object.values(ESSAYS).map(({ text, marks }) => [text, marks[marker]]),
  );
}

/** A page in a context of its own, which records its requests in `requests`. */
async function newPage(
  browser: Browser,
  requests: ApiRequest[][],
): Promise<Page> {
  const context = await browser.newContext();
  const page = await context.newPage();
  requests.push(recordApiRequests(page));
  return page;
}

/** Presses the button or the link `name` of `page` with the keyboard. */
async function press(
  page: Page,
  role: "button" | "link",
  name: string,
): Promise<void> {
  await reach(page, page.getByRole(role, { name, exact: true }));
  await page.keyboard.press("Enter");
}

/**
 * Puts the question `question`, which `page` shows, in a test of its own,
 * whose explanations are read after each question where it is one `toPractise`,
 * and gives that to the one candidate of `group`, each step with the keyboard
 * and from where the one before it ends.
 */
async function giveToClass(
  page: Page,
  question: string,
  group: string,
  { toPractise = false } = {},
): Promise<{
  readonly id: string;
  readonly codes: Awaited<ReturnType<typeof publish>>;
}> {
  const heading = page.getByRole("heading", { level: 1 });
  await press(page, "link", ITEM_BANK.itemBank.putInNewTest(1));
  const title = `Test of ${group}`;
  await reach(
    page,
    page.getByRole("textbox", { name: ITEM_BANK.assembly.title }),
  );
  await page.keyboard.type(title);
  await expect(page.getByRole("main")).toContainText(question);
  if (toPractise) {
    const { explanationsWhen, testSettings } = ITEM_BANK.assembly;
    await page.locator("summary", { hasText: testSettings }).press("Enter");
    await page
      .getByRole("radio", { name: explanationsWhen.after_each_item.label })
      .press(" ");
  }
  await press(page, "button", ITEM_BANK.assembly.submitNew);
  await expect(heading).toHaveText(title);

  await press(page, "link", ITEM_BANK.itemBank.useInExamination);
  await expect(blankOf(page, "test")).toHaveText(title);
  await reach(page, blankOf(page, "takers"));
  await page.keyboard.press("Enter");
  await reach(page, page.getByRole("checkbox", { name: group, exact: true }));
  await page.keyboard.press("Space");
  await page.keyboard.press("Escape");
  await openNow(page);
  await press(page, "button", EXAMINATIONS.examinations.submitCreate);
  await expect(heading).toHaveText(`${title}, ${group}`);
  const examination = new URL(page.url()).pathname;
  const id = examination.split("/").at(-1) ?? "";
  await chooseResults(page, id, { atCompletion: false, solutions: "at_close" });
  await page.goto(examination);
  await reach(
    page,
    page.getByRole("button", { name: EXAMINATIONS.examinations.publish(1) }),
  );
  return { id, codes: await publish(page, 1) };
}

/**
 * The first of the suite, since the organisation has no question before it.
 *
 * platform/staff-interface/questions#From an empty item bank to an examination
 */
test(
  "an administrator of a new organisation writes a question, previews it, saves it, and gives it to a class with the keyboard alone, each step offered where the one before it ends, and a candidate answers it",
  { tag: "@first" },
  async ({ browser }) => {
    const requests: ApiRequest[][] = [];
    const page = await newPage(browser, requests);
    await joinStaff(
      page,
      createAdministrator(`first.${MARK}@example.org`, "Dewi Lestari"),
    );
    const group = `Year 7 ${MARK}`;
    const eka = { name: "Eka Putri", reference: `${MARK}-0` };
    await importCandidates(page, [eka], group);

    const act = (role: "button" | "link", name: string) =>
      press(page, role, name);
    const heading = page.getByRole("heading", { level: 1 });
    const question = `Which planet is known as the red planet? ${MARK}`;
    await act("link", WORDS.areas.itemBank);
    await act("link", ITEM_BANK.itemBank.writeQuestion);
    await expect(heading).toBeFocused();
    for (const [label, text] of [
      [QUESTION.text, question],
      [QUESTION.option(1), "Venus"],
      [QUESTION.option(2), "Mars"],
      [QUESTION.option(3), "Jupiter"],
      [QUESTION.option(4), "Saturn"],
    ] as const) {
      await reach(page, page.getByLabel(label, { exact: true }));
      await page.keyboard.type(text);
    }
    await reach(page, page.getByRole("radio").first());
    await page.keyboard.press("ArrowDown");

    await reach(
      page,
      page.locator("summary", { hasText: QUESTION.explanation }),
    );
    await page.keyboard.press("Enter");
    await reach(page, page.getByLabel(QUESTION.explanation, { exact: true }));
    await page.keyboard.type(EXPLANATION);

    await act("button", QUESTION.preview);
    await expect(page.getByRole("radio", { name: "Mars" })).toBeVisible();
    await act("link", QUESTION.back);
    await act("button", QUESTION.save);
    await expect(heading).toHaveText(question);

    const { id, codes } = await giveToClass(page, question, group);
    const examination = `/examinations/${id}`;
    const candidate = await newPage(browser, []);
    await enterCode(candidate, codes.get(eka.reference) ?? "");
    await expectPage(candidate, `Wait to be let in, ${eka.name}.`);
    await page.goto(`${examination}/invigilation`);
    await admit(page, eka);
    await startAttempt(candidate, eka.name);
    await candidate.getByRole("radio", { name: "Mars" }).press(" ");
    await expect(candidate.getByText(EXPLANATION)).toHaveCount(0);
    await expect(candidate.getByText("Saved", { exact: true })).toBeVisible();
    await endTest(candidate);
    await expect(candidate.getByText(EXPLANATION)).toHaveCount(0);
    await expectPage(candidate, "Done. All your answers are saved.");

    // The explanation is read once the result is, and not before.
    await closeExamination(page, id);
    await releaseOthers(page, id, 1);
    await enterCode(candidate, codes.get(eka.reference) ?? "");
    await candidate
      .getByRole("button", { name: "See the answers and explanations" })
      .click();
    await expect(candidate.getByText(EXPLANATION)).toBeVisible();
    expect(undescribedRequests(requests.flat())).toEqual([]);
  },
);

/** platform/test-assembly#Explanation after each item */
test("a wrong word is marked in one part of a question and corrected in the next, each for a point of its own, and explained once the candidate has the answer checked", async ({
  browser,
}) => {
  const page = await newPage(browser, []);
  await joinStaff(
    page,
    createAdministrator(`parts.${MARK}@example.org`, "Sari Dewi"),
  );
  const group = `Year 8 ${MARK}`;
  const fajar = { name: "Fajar Nugroho", reference: `${MARK}-9` };
  await importCandidates(page, [fajar], group);

  await page.goto("/item-bank/questions/new");
  const kinds = page.getByLabel(QUESTION.kind, { exact: true });
  await kinds.selectOption({ label: QUESTION.moreKinds });
  await page
    .getByRole("button", { name: QUESTION.kindDescriptions.parts })
    .click();
  const text = `Find the wrong word, and correct it. ${MARK}`;
  await page.getByLabel(QUESTION.textBefore, { exact: true }).fill(text);
  await kinds.nth(1).selectOption({ label: ITEM_BANK.questionKinds.words });
  const sentence = page.getByLabel(QUESTION.markedText, { exact: true });
  for (const word of ["Mars", "orbit", "the", "Sun"]) {
    await sentence.press("ControlOrMeta+End");
    await page.keyboard.type(`${word} `);
    await page.keyboard.press("ArrowLeft");
    await page
      .getByRole("button", { name: QUESTION.markWords, exact: true })
      .click();
  }
  await page.getByRole("checkbox", { name: "orbit" }).press(" ");
  await page
    .getByLabel(QUESTION.text, { exact: true })
    .fill("What should stand there?");
  await page.getByLabel(QUESTION.option(1), { exact: true }).fill("orbits");
  await page.getByLabel(QUESTION.option(2), { exact: true }).fill("orbiting");
  await page.getByRole("radio").first().press(" ");
  await page
    .locator("summary", { hasText: QUESTION.explanation })
    .press("Enter");
  await page
    .getByLabel(QUESTION.explanation, { exact: true })
    .fill("One planet orbits.");
  await press(page, "button", QUESTION.save);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(text);
  const { id, codes } = await giveToClass(page, text, group, {
    toPractise: true,
  });

  const candidate = await newPage(browser, []);
  await enterCode(candidate, codes.get(fajar.reference) ?? "");
  await expectPage(candidate, `Wait to be let in, ${fajar.name}.`);
  await page.goto(`/examinations/${id}/invigilation`);
  await admit(page, fajar);
  await startAttempt(candidate, fajar.name);
  await candidate.getByRole("checkbox", { name: "orbit" }).press(" ");
  await candidate.getByRole("radio", { name: "orbits" }).press(" ");
  await expect(candidate.getByText("Saved", { exact: true })).toBeVisible();
  await press(candidate, "button", "Check my answer");
  await expect(
    candidate
      .getByRole("paragraph")
      .filter({ hasText: /^One planet orbits\.$/ }),
  ).toBeVisible();
  await expect(
    candidate.getByRole("button", { name: "Check my answer" }),
  ).toBeFocused();
  await endTest(candidate);
  await expectPage(candidate, "Done. All your answers are saved.");
  await closeExamination(page, id);
  await releaseOthers(page, id, 1);
  await expectResult(candidate, codes.get(fajar.reference) ?? "", "100 of 100");
});

/**
 * platform/marking#Spoken answer marked
 * platform/questions#Spoken question at the candidate's own pace
 */
test("a spoken answer is asked for, begun early and heard by its candidate, and heard by the marker who marks it", async ({
  browser,
}) => {
  const page = await newPage(browser, []);
  await joinStaff(
    page,
    createAdministrator(`spoken.${MARK}@example.org`, "Wayan Surya"),
  );
  const [marker] = await signInStaff(
    page,
    ["marker"] as const,
    () => newPage(browser, []),
    MARK,
  );
  const group = `Year 9 ${MARK}`;
  const gita = { name: "Gita Permata", reference: `${MARK}-8` };
  await importCandidates(page, [gita], group);

  await page.goto("/item-bank/questions/new");
  const field = (label: string) => page.getByLabel(label, { exact: true });
  const text = `Say why Mars is red. ${MARK}`;
  const guide = "Names the rust in its dust.";
  await field(QUESTION.kind).selectOption({
    label: ITEM_BANK.questionKinds.spoken,
  });
  await field(QUESTION.text).fill(text);
  await field(QUESTION.prepareSeconds).fill("600");
  await field(QUESTION.speakSeconds).fill("3");
  await field(QUESTION.beginEarly).check();
  await field(QUESTION.playback).check();
  await field(WORDS.guideForMarkers).fill(guide);
  await field(QUESTION.points).fill("4");
  await press(page, "button", QUESTION.save);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(text);
  const { id, codes } = await giveToClass(page, text, group);

  const candidate = await newPage(browser, []);
  const code = codes.get(gita.reference) ?? "";
  await enterCode(candidate, code);
  await expectPage(candidate, `Wait to be let in, ${gita.name}.`);
  await page.goto(`/examinations/${id}/invigilation`);
  await admit(page, gita);
  await checkDevice(candidate);
  await startAttempt(candidate, gita.name);
  await press(candidate, "button", "Start recording now");
  await expect(candidate.getByText("The answer is recorded.")).toBeVisible();
  await expect(candidate.getByText("Saved", { exact: true })).toBeVisible();
  await press(candidate, "button", "Play your recording");
  for (const name of ["Stop playing", "Play your recording"]) {
    await expect(candidate.getByRole("button", { name })).toBeVisible();
  }
  await endTest(candidate);
  await expectPage(candidate, "Done. All your answers are saved.");

  await openMarking(marker, `Test of ${group}, ${group}`, 1);
  await expect(marker.getByText(guide)).toBeVisible();
  const recording = marker.getByRole("group", {
    name: EXAMINATIONS.marking.recording("1"),
  });
  const play = recording.getByRole("button", {
    name: WORDS.recording.play,
    exact: true,
  });
  // It is disabled until the browser knows the length of the recording.
  await expect(play).toBeEnabled();
  await play.press("Enter");
  // It has played for a second or more of the three.
  await expect(recording).toContainText(/0:0[1-3] of 0:0[23]/);
  await marker
    .getByRole("group", { name: EXAMINATIONS.marking.yourMark })
    .getByRole("button", { name: "3", exact: true })
    .press("Enter");
  await press(marker, "button", EXAMINATIONS.marking.recordMark("3"));
  await expect(marker.locator(".staff-toast")).toContainText(
    EXAMINATIONS.marking.recorded("3"),
  );

  await closeExamination(page, id);
  await releaseOthers(page, id, 1);
  await expectResult(candidate, code, "75 of 100");
});

/**
 * platform/staff-interface/navigation#From a package to released results
 * platform/staff-interface/navigation#Requests of a whole examination
 * platform/staff-interface/invigilation#Break seen as it starts
 * platform/candidate-interface#Requests of an attempt
 */
test("an examination is held by its staff and taken by 3 candidates through both interfaces alone, from the import of a package to results released, and one corrected", async ({
  browser,
}) => {
  const staffRequests: ApiRequest[][] = [];
  const candidateRequests: ApiRequest[][] = [];
  const staffPage = () => newPage(browser, staffRequests);
  const candidatePage = () => newPage(browser, candidateRequests);

  const administrator = await staffPage();
  await joinStaff(
    administrator,
    createAdministrator(`administrator.${MARK}@example.org`, "Rina Halim"),
  );
  const [author, invigilator, firstMarker, secondMarker, adjudicator] =
    await signInStaff(
      administrator,
      ["author", "invigilator", "marker", "marker", "marker"] as const,
      staffPage,
      MARK,
    );

  // The examination is prepared.
  const planets = `Planets, ${MARK}`;
  await prepareTest(author, planets);
  const group = `Year 12 ${MARK}`;
  await importCandidates(invigilator, [ANI, BUDI, CITRA], group);
  await stateAccessNeeds(invigilator, ANI);
  const title = `Mars, ${MARK}`;
  const id = await createExamination(invigilator, {
    title,
    test: planets,
    group,
    breakMinutes: 10,
  });
  const codes = await publish(invigilator, 3);
  const codeOf = ({ reference }: { readonly reference: string }) =>
    codes.get(reference) ?? "";

  // The candidates enter, wait, and are admitted.
  const ani = await candidatePage();
  const budi = await candidatePage();
  const citra = await candidatePage();
  await invigilator.goto(`/examinations/${id}/invigilation`);
  for (const [page, candidate] of [
    [ani, ANI],
    [budi, BUDI],
    [citra, CITRA],
  ] as const) {
    await enterCode(page, codeOf(candidate));
    await expectPage(page, `Wait to be let in, ${candidate.name}.`);
    await expect(page.getByText(title)).toBeVisible();
    await admit(invigilator, candidate);
    await startAttempt(page, candidate.name);
    await answerMoons(page);
  }

  // platform/candidates#Needs stated without a document
  // Ani has the time and the text the form of the access needs gave.
  /** The seconds left on `page`, and the size of its question. */
  const givenOn = async (page: Page) => {
    const time = await page.locator('[part="time"]').innerText();
    return {
      // Written as 44:56, and as 1:30:00 from an hour on.
      seconds: time
        .split(/[:.]/)
        .reduce((total, part) => total * 60 + Number(part), 0),
      size: await page
        .locator("provatia-item [part=body]")
        .evaluate((body) => getComputedStyle(body).fontSize),
    };
  };
  const [given, usual] = [await givenOn(ani), await givenOn(citra)];
  expect(given.seconds).toBeGreaterThan(40 * 60);
  expect(given.seconds).toBeLessThanOrEqual(45 * 60);
  expect(given.size).toBe("32px");
  expect(usual.seconds).toBeLessThanOrEqual(30 * 60);
  expect(usual.size).not.toBe(given.size);

  // Ani alone may take a break, which the invigilator sees and Ani ends.
  await expect(citra.getByRole("button", { name: "Take a break" })).toHaveCount(
    0,
  );
  await takeBreak(ani, () => observeBreak(invigilator, ANI.name));

  // Budi's computer fails him, and he goes on at another with his answer.
  const budiElsewhere = await candidatePage();
  await enterCode(budiElsewhere, codeOf(BUDI));
  await expectPage(budiElsewhere, `Wait to be let in, ${BUDI.name}.`);
  await admit(invigilator, BUDI);
  await expect(budiElsewhere.getByRole("radio", { name: "Two" })).toBeChecked();
  await budi.locator('[part="next"]').click();
  await expectPage(budi, "Your examination goes on elsewhere");

  await recordIncident(invigilator, CITRA.name, "A telephone rang in her bag.");

  await writeEssayAndEnd(ani, ESSAYS.ani.text);
  await writeEssayAndEnd(budiElsewhere, ESSAYS.budi.text);
  await writeEssayAndEnd(citra, ESSAYS.citra.text);

  // Two markers mark each essay, and are 3 apart on Citra's.
  await openMarking(firstMarker, title, 3);
  await markEssays(firstMarker, marksOf(0));
  await openMarking(secondMarker, title, 3);
  await markEssays(secondMarker, marksOf(1));

  await adjudicator.goto("/");
  await adjudicator.getByRole("link", { name: title }).click();
  const question = adjudicator.getByRole("listitem").filter({ hasText: ESSAY });
  await expect(question).toContainText(EXAMINATIONS.marking.toDecide(1));
  await expect(question).toContainText(EXAMINATIONS.marking.marked(2));
  await adjudicator
    .getByRole("button", {
      name: EXAMINATIONS.marking.ofItem(
        EXAMINATIONS.marking.takes.adjudication,
        ESSAY,
      ),
    })
    .click();
  await expect(
    adjudicator.getByRole("group", { name: "Why is Mars red?" }),
  ).toHaveText(ESSAYS.citra.text);
  await expect(adjudicator.getByRole("definition")).toHaveText(
    ESSAYS.citra.marks.map((mark) =>
      EXAMINATIONS.results.scoreOf(String(mark), "5"),
    ),
  );
  await adjudicator.keyboard.press("1");
  await adjudicator.keyboard.press("Enter");
  await expect(adjudicator.locator(".staff-toast")).toContainText(
    EXAMINATIONS.marking.recorded("1"),
  );

  // Ani and Budi read their results first. The essay gives the higher of
  // two marks within the tolerance, and the first item 1. That item declares
  // no greatest score, so neither does the test.
  await closeExamination(administrator, id);
  await readBreak(administrator, id, ANI.name);
  await releaseChosen(administrator, id, [ANI.name, BUDI.name]);
  await expectResult(ani, codeOf(ANI), "6 (5 to pass)");
  await expectPassed(ani, "Yes", "6");
  await expectResult(budiElsewhere, codeOf(BUDI), "4 (5 to pass)");
  await expectPassed(budiElsewhere, "No", "4");
  await enterCode(citra, codeOf(CITRA));
  await expectPage(citra, "This examination is closed");

  await releaseHeld(administrator, id, 1);
  await expectResult(citra, codeOf(CITRA), "2 (5 to pass)");
  await expectPassed(citra, "No", "2");

  await correctEssay(administrator, id, {
    name: BUDI.name,
    score: 4,
    reason: "Appeal 2027-014 upheld",
  });
  await expectResult(budiElsewhere, codeOf(BUDI), "5 (5 to pass)");
  await expectPassed(budiElsewhere, "Yes", "5");

  expect(undescribedRequests(staffRequests.flat())).toEqual([]);
  expect(requestsOutsideCandidateEndpoints(candidateRequests.flat())).toEqual(
    [],
  );
});
