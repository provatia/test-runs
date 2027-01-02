/**
 * What the runs in a browser of every reference simulation share: the
 * examination an administrator prepares of it, and the question screen as
 * its candidates use it.
 */
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";

import {
  type Browser,
  type BrowserContextOptions,
  expect,
  type Locator,
  type Page,
} from "@playwright/test";
import { createAdministrator } from "@provatia/platform-testing/platform";
import { changeThrough } from "@provatia/platform-testing/staff-screens";
import { checkAnswers } from "@provatia/player-testing/end-test";

import { untilPressesCount } from "./candidate.ts";
import {
  type Candidate,
  chooseResults,
  createExamination,
  type ExaminationSettings,
  importCandidates,
  importPackage,
  joinStaff,
  publish,
  type ResultSettings,
  stateCohortScores,
} from "./staff.ts";
import { writeSimulation } from "./written-simulations.ts";

/** The name of the administrator of each examination. */
export const ADMINISTRATOR = "Rina Halim";

/** An examination of a reference simulation, published to its candidates. */
export interface Examination {
  /** The page of the administrator, who holds every scope. */
  readonly administrator: Page;
  /** The identifier of the examination. */
  readonly id: string;
  /** The access code of `candidate`. */
  readonly codeOf: (candidate: Candidate) => string;
}

/** A page of a browser context of its own, with `options`. */
export async function newPage(
  browser: Browser,
  options: BrowserContextOptions = {},
): Promise<Page> {
  return (await browser.newContext(options)).newPage();
}

/**
 * Has an administrator import the reference simulation of the programme
 * `programme`, whose test is `test`, and the `candidates`, and publish an
 * examination of it to them, whose names `mark` sets apart from those of
 * another run. It has the settings given, and admits each candidate as
 * their code is entered, unless they say otherwise.
 */
export async function publishExamination(
  browser: Browser,
  {
    programme,
    test,
    candidates,
    mark,
    atCompletion,
    solutions,
    mayCancel,
    rank,
    scoreBoard,
    scoreReports,
    ...settings
  }: ExaminationSettings &
    ResultSettings & {
      readonly programme: string;
      readonly test: string;
      readonly candidates: readonly Candidate[];
      readonly mark: string;
    },
): Promise<Examination> {
  const administrator = await newPage(browser);
  await joinStaff(
    administrator,
    createAdministrator(`administrator.${mark}@example.org`, ADMINISTRATOR),
  );
  const simulation = writeSimulation(programme);
  await importPackage(administrator, new URL("package/", simulation), test);
  const group = `${test} ${mark}`;
  await importCandidates(administrator, candidates, group);
  const id = await createExamination(administrator, {
    title: `${test}, ${mark}`,
    test,
    group,
    admitsByCode: true,
    ...settings,
  });
  const cohort = new URL("cohort-scores.json", simulation);
  if (existsSync(cohort)) {
    await stateCohortScores(administrator, id, fileURLToPath(cohort));
  }
  const results = {
    atCompletion,
    solutions,
    mayCancel,
    rank,
    scoreBoard,
    scoreReports,
  };
  if (Object.values(results).some(Boolean)) {
    await chooseResults(administrator, id, results);
  }
  // Stating cohort scores, or choosing the results, leaves another screen.
  await administrator.goto(`/examinations/${id}`);
  const codes = await publish(administrator, candidates.length);
  return {
    administrator,
    id,
    codeOf: ({ reference }) => codes.get(reference) ?? "",
  };
}

/** The PNP document that asks for keyword translation into Indonesian. */
export const KEYWORDS_IN_INDONESIAN = pnpDocument(
  '<keyword-translation xml:lang="id"/><activate-at-initialization-set><keyword-translation/></activate-at-initialization-set>',
);

/**
 * Gives the candidate record of `reference`, through the staff session of
 * `administrator`, the PNP document `pnp`.
 */
export async function givePnp(
  administrator: Page,
  reference: string,
  pnp: string,
): Promise<void> {
  const origin = new URL(administrator.url()).origin;
  const records = await administrator.request.get(
    `/v1/candidate-records?starts_with=${reference}`,
  );
  const { data } = (await records.json()) as {
    data: { id: string; reference: string }[];
  };
  const record = data.find((candidate) => candidate.reference === reference);
  const patched = await changeThrough(
    administrator.request,
    origin,
    `/v1/candidate-records/${record?.id ?? ""}`,
    { pnp_document: pnp },
  );
  expect(patched.status()).toBe(200);
}

/**
 * The label a candidate reads of a score that the reference simulation
 * computes from a placeholder, `label` naming it the simulation's estimate.
 */
export function estimate(label: string): string {
  return `${label}, perkiraan simulasi (simulation estimate)`;
}

/**
 * The option `label` of the question shown, by its place among them: its
 * name may be words, a picture's, or, where they are only heard, its label.
 */
export function option(page: Page, label: string) {
  return page.getByRole("radio").nth("ABCDE".indexOf(label));
}

/** Expects the change just made to the question shown to be saved. */
export async function expectSaved(page: Page): Promise<void> {
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
}

/** Chooses the option labelled `label` of the question shown. */
export async function answer(page: Page, label: string): Promise<void> {
  await option(page, label).click();
  await expect(option(page, label)).toBeChecked();
  await expectSaved(page);
}

/**
 * The question shown, by its identifier in the package, which is that of its
 * section and its number there, such as `FIS-01`, or `undefined` until one is
 * shown. A candidate reads its place among those they are given.
 */
export async function questionShown(page: Page): Promise<string | undefined> {
  return page
    .locator("provatia-item")
    .evaluate((item: HTMLElement & { itemKey?: string }) => item.itemKey);
}

/**
 * Goes on from each question of a part whose questions do not open again,
 * past the check of each one not answered, until `until` is shown. After
 * each press it waits for what the press brings, the check or another
 * question, and then until the navigation is no longer busy: a move ends
 * before the question it reaches is shown, and a press then would carry
 * the candidate past it.
 */
export async function through(page: Page, until: Locator): Promise<void> {
  const navigation = page.locator("provatia-navigation");
  const goOn = page.locator('provatia-answer-check [part="go-on"]');
  const settled = () => expect(navigation).not.toHaveAttribute("busy");
  await settled();
  while (!(await until.isVisible())) {
    await expect.poll(() => questionShown(page)).toBeDefined();
    const left = await questionShown(page);
    const hasMoved = async () =>
      ![undefined, left].includes(await questionShown(page));
    await navigation.locator('[part="next"]').click();
    await expect
      .poll(async () => (await goOn.isVisible()) || (await hasMoved()))
      .toBe(true);
    if (await goOn.isVisible()) {
      await goOn.click();
      await expect.poll(hasMoved).toBe(true);
    }
    await settled();
  }
}

/**
 * Presses `control` every few seconds while a least time holds the candidate
 * at the screen that shows `held`, until they are past it.
 */
export async function waitOut(held: Locator, control: Locator): Promise<void> {
  let pressedAt = -Infinity;
  await expect(held).toBeVisible();
  await expect(async () => {
    if (await held.isVisible()) {
      await control.click();
      pressedAt = Date.now();
    }
    await expect(held).toBeHidden({ timeout: 5_000 });
  }).toPass({ timeout: 60_000, intervals: [5_000] });
  await untilPressesCount(held.page(), pressedAt);
}

/** The page before the end of a part or of the test. */
function check(page: Page): Locator {
  return page.locator('provatia-answer-check [part="check"]');
}

/**
 * Goes from the question shown to the next part once its least time has
 * passed, past its page before the end, which offers the end of the test
 * first where questions of a linear part are still to come.
 */
export async function endPart(page: Page): Promise<void> {
  await checkAnswers(page);
  const ends = page.locator('provatia-answer-check [part="end-test-part"]');
  const turns = page.locator('provatia-answer-check [part="to-end-test-part"]');
  await ends.or(turns).first().waitFor();
  if (await turns.isVisible()) {
    await turns.click();
  }
  await waitOut(check(page), ends);
}

/**
 * The control of the page before the end that ends the part, or the test
 * where no part follows.
 */
export function endControl(page: Page) {
  return page.locator(
    'provatia-answer-check [part="end-test"], provatia-answer-check [part="end-test-part"]',
  );
}

/**
 * Goes from the question shown past its page before the end, ending the
 * part, or the test where no part follows, once its least time has passed.
 */
export async function endPartOrTest(page: Page): Promise<void> {
  await checkAnswers(page);
  await waitOut(check(page), endControl(page));
}

/** The control that opens the list of questions. */
export function place(page: Page) {
  return page.locator('provatia-navigation [part="place"]');
}

/** The number of a question, or the first and the last of an item of several. */
export type QuestionNumber = number | readonly [first: number, last: number];

/** `number` as the candidate reads it. */
function named(number: QuestionNumber): string {
  return typeof number === "number"
    ? `Question ${String(number)}`
    : `Questions ${number.join(" to ")}`;
}

/** The question shown, while it is question `number`. */
export function question(page: Page, number: QuestionNumber): Locator {
  return page.locator('provatia-player [part="item"]').filter({
    has: page.locator("#item-label", {
      hasText: new RegExp(`^\\s*${named(number)}( of \\d+)?\\s*$`),
    }),
  });
}

/**
 * Expects the question shown to be question `number` of `count`, as the first
 * words of its region say in every test part.
 */
export async function expectPlace(
  page: Page,
  number: QuestionNumber,
  count: number,
): Promise<void> {
  await expect(page.locator("provatia-player #item-label")).toHaveText(
    `${named(number)} of ${String(count)}`,
  );
}

/** Opens question `number` of `count` from the list of questions. */
export async function open(
  page: Page,
  number: QuestionNumber,
  count: number,
): Promise<void> {
  await place(page).click();
  await page
    .getByRole("button", { name: new RegExp(`^${named(number)}, `) })
    .click();
  const pressedAt = Date.now();
  await expectPlace(page, number, count);
  await untilPressesCount(page, pressedAt);
}
