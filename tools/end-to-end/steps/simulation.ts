/**
 * What the runs in a browser of every reference simulation share: the
 * examination an administrator prepares of it, and the question screen as
 * its candidates use it.
 */
import { existsSync, readFileSync } from "node:fs";

import {
  type Browser,
  type BrowserContextOptions,
  expect,
  type Locator,
  type Page,
} from "@playwright/test";
import { checkAnswers } from "@provatia/browser-testing/end-test";
import { createAdministrator } from "@provatia/platform-testing/platform";
import {
  changeThrough,
  signIn,
} from "@provatia/platform-testing/staff-screens";

import {
  acceptInvitation,
  type Candidate,
  chooseResults,
  type CohortScore,
  createExamination,
  importCandidates,
  importPackage,
  publish,
  stateCohortScores,
} from "./staff.ts";

/** The time zone of the browsers. */
export const TIME_ZONE = "Asia/Jakarta";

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
 * examination of it to them, which admits each as their code is entered, as
 * a simulation is taken unless `admitsByCode` is false, whose end waits
 * for every answer where `endWaits` holds, which warns at `warningMinutes`
 * where given, offers contrast, larger text, and notes to every candidate
 * where `offersSupports` holds, whose first option confirmed is a final
 * answer where `finalWhenChosen` holds, which lets at most
 * `exposureLimit` per cent of its candidates see a question where given,
 * and whose names `mark` sets apart from those of another run. Its
 * candidates read their results released as each attempt ends where
 * `atCompletion`, which they may cancel where `mayCancel`, with their
 * answers and the solutions from the time `solutions` gives, and the
 * entries are ranked by the outcomes of `rank`, which candidates see where
 * its `isRead`, within its `cut` where it states one; where `scoreBoard`,
 * its score board is on; where `scoreReports`, each final result is issued
 * as a score report; where `checksMicrophone`, its candidates check
 * their sound and microphone before Start; and `markers` staff members or
 * programs mark each response.
 */
export async function publishExamination(
  browser: Browser,
  {
    programme,
    test,
    candidates,
    mark,
    admitsByCode = true,
    endWaits = false,
    warningMinutes,
    offersSupports = false,
    finalWhenChosen = false,
    exposureLimit,
    startCodeMinutes,
    atCompletion = false,
    solutions,
    mayCancel = false,
    rank,
    scoreBoard = false,
    scoreReports = false,
    checksMicrophone = false,
    markers,
  }: {
    readonly programme: string;
    readonly test: string;
    readonly candidates: readonly Candidate[];
    readonly mark: string;
    readonly admitsByCode?: boolean;
    readonly endWaits?: boolean;
    readonly warningMinutes?: number;
    readonly offersSupports?: boolean;
    readonly finalWhenChosen?: boolean;
    readonly exposureLimit?: number;
    readonly startCodeMinutes?: number;
    readonly atCompletion?: boolean;
    readonly solutions?: "at_close" | "at_completion";
    readonly mayCancel?: boolean;
    readonly rank?: Parameters<typeof chooseResults>[2]["rank"];
    readonly scoreBoard?: boolean;
    readonly scoreReports?: boolean;
    readonly checksMicrophone?: boolean;
    readonly markers?: 1 | 2;
  },
): Promise<Examination> {
  const administrator = await newPage(browser);
  const emailAddress = `administrator.${mark}@example.org`;
  const enrolled = await acceptInvitation(
    administrator,
    createAdministrator(emailAddress, ADMINISTRATOR),
    emailAddress,
  );
  await signIn(administrator, enrolled, enrolled.step);
  await importPackage(
    administrator,
    new URL(`../../../programmes/${programme}/package/`, import.meta.url),
    test,
  );
  const group = `${test} ${mark}`;
  await importCandidates(administrator, candidates, group);
  const id = await createExamination(administrator, {
    title: `${test}, ${mark}`,
    test,
    group,
    timeZone: TIME_ZONE,
    isAutomatic: admitsByCode,
    endWaits,
    ...(warningMinutes === undefined ? {} : { warningMinutes }),
    offersSupports,
    finalWhenChosen,
    ...(exposureLimit === undefined ? {} : { exposureLimit }),
    ...(startCodeMinutes === undefined ? {} : { startCodeMinutes }),
    checksMicrophone,
    ...(markers === undefined ? {} : { markers }),
  });
  // The cohort scores the reference simulation states beside its package.
  const cohort = new URL(
    `../../../programmes/${programme}/cohort-scores.json`,
    import.meta.url,
  );
  if (existsSync(cohort)) {
    await stateCohortScores(
      administrator,
      id,
      JSON.parse(readFileSync(cohort, "utf8")) as readonly CohortScore[],
    );
  }
  if (
    atCompletion ||
    solutions !== undefined ||
    mayCancel ||
    rank !== undefined ||
    scoreBoard ||
    scoreReports
  ) {
    await chooseResults(administrator, id, {
      atCompletion,
      ...(solutions === undefined ? {} : { solutions }),
      mayCancel,
      scoreBoard,
      scoreReports,
      ...(rank === undefined ? {} : { rank }),
    });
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
export const KEYWORDS_IN_INDONESIAN = `<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><keyword-translation xml:lang="id"/><activate-at-initialization-set><keyword-translation/></activate-at-initialization-set></access-for-all-pnp>`;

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
  // The number of the first question shown: its prompt may state it in two
  // languages at once, and an item may hold several questions.
  const number = async () => {
    const prompts = await page
      .getByText(/^(Soal nomor|Questions?) \d+( (sampai|to) \d+)?:/)
      .filter({ visible: true })
      .allTextContents();
    return /\d+/.exec(prompts[0] ?? "")?.[0];
  };
  const settled = () => expect(navigation).not.toHaveAttribute("busy");
  await settled();
  while (!(await until.isVisible())) {
    await expect.poll(number).toBeDefined();
    const left = await number();
    const hasMoved = async () => ![undefined, left].includes(await number());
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
 * Goes from the question shown to the next part, past its page before the
 * end, which offers the end of the test first where questions of a linear
 * part are still to come.
 */
export async function endPart(page: Page): Promise<void> {
  await checkAnswers(page);
  const ends = page.locator('provatia-answer-check [part="end-test-part"]');
  const turns = page.locator('provatia-answer-check [part="to-end-test-part"]');
  await ends.or(turns).first().waitFor();
  if (await turns.isVisible()) {
    await turns.click();
  }
  await ends.click();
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
 * part, or the test where no part follows.
 */
export async function endPartOrTest(page: Page): Promise<void> {
  await checkAnswers(page);
  await endControl(page).click();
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

/**
 * Expects the question shown to be question `number` of `count`, as the name
 * of its region says in every test part.
 */
export async function expectPlace(
  page: Page,
  number: QuestionNumber,
  count: number,
): Promise<void> {
  await expect(
    page.locator('provatia-player [part="item"]'),
  ).toHaveAccessibleName(`${named(number)} of ${String(count)}`);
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
  await expectPlace(page, number, count);
}
