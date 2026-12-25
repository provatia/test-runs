/**
 * What the tests of the screens share: the test whose every request of the
 * API must be one the published description names, the same with the staff
 * session of an administrator, and the screen check of what a page shows.
 */
import {
  test as base,
  expect,
  type Locator,
  type Page,
} from "@playwright/test";
import type { AcceptedIncomplete } from "@provatia/browser-testing/wcag";
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import type {
  CandidateRecord,
  DisclosedAccessCode,
  Entry,
  Examination,
  Group,
  InvitedStaffMember,
  StaffMember,
  TakenResponse,
  Test,
  TestTemplate,
  TestTemplates,
} from "@provatia/platform-client";
import { answerAndEnd, enter } from "@provatia/platform-testing/candidates";
import {
  editedPackage,
  type PackageEdit,
} from "@provatia/platform-testing/packages";
import {
  type ApiRequest,
  checkScreen as checkShown,
  reach,
  recordApiRequests,
  undescribedRequests,
} from "@provatia/platform-testing/screen-check";
import {
  type Enrolled,
  enrolledAdministrator,
  enrollWithLink,
} from "@provatia/platform-testing/staff-members";
import {
  asStaff,
  importPackage,
  keepSignInFresh,
  staffSessionCookie,
  staffSessionForBrowser,
} from "@provatia/platform-testing/staff-session";
import {
  ENGLISH as PLAYER,
  INDONESIAN as PLAYER_IN_INDONESIAN,
} from "@provatia/player-components/locales";
import { basename } from "node:path";

import { ENGLISH as ACCESS_NEEDS } from "../../src/locales/access-needs/english.ts";
import { INDONESIAN as NEEDS_IN_INDONESIAN } from "../../src/locales/access-needs/indonesian.ts";
import type { AccessNeedsStrings } from "../../src/locales/access-needs/strings.ts";
import { ENGLISH as CANDIDATES } from "../../src/locales/candidates/english.ts";
import { INDONESIAN as CANDIDATES_IN_INDONESIAN } from "../../src/locales/candidates/indonesian.ts";
import type { CandidatesStrings } from "../../src/locales/candidates/strings.ts";
import { ENGLISH as CSV_IMPORT } from "../../src/locales/csv-import/english.ts";
import { INDONESIAN as CSV_IMPORT_IN_INDONESIAN } from "../../src/locales/csv-import/indonesian.ts";
import type { CsvImportStrings } from "../../src/locales/csv-import/strings.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import { INDONESIAN as EXAMINATIONS_IN_INDONESIAN } from "../../src/locales/examinations/indonesian.ts";
import type { ExaminationsStrings } from "../../src/locales/examinations/strings.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import { INDONESIAN as ITEM_BANK_IN_INDONESIAN } from "../../src/locales/item-bank/indonesian.ts";
import type { ItemBankStrings } from "../../src/locales/item-bank/strings.ts";
import type { Language, Strings } from "../../src/locales/locale.ts";
import { ENGLISH as NEW_TEST } from "../../src/locales/new-test/english.ts";
import { INDONESIAN as NEW_TEST_IN_INDONESIAN } from "../../src/locales/new-test/indonesian.ts";
import type { NewTestStrings } from "../../src/locales/new-test/strings.ts";
import { ENGLISH as QUESTION } from "../../src/locales/question/english.ts";
import { INDONESIAN as QUESTION_IN_INDONESIAN } from "../../src/locales/question/indonesian.ts";
import type { QuestionStrings } from "../../src/locales/question/strings.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import { INDONESIAN as SETTINGS_IN_INDONESIAN } from "../../src/locales/settings/indonesian.ts";
import type { SettingsStrings } from "../../src/locales/settings/strings.ts";
import { ENGLISH as TEXT_EDITOR } from "../../src/locales/text-editor/english.ts";
import { INDONESIAN as TEXT_EDITOR_IN_INDONESIAN } from "../../src/locales/text-editor/indonesian.ts";
import type { TextEditorStrings } from "../../src/locales/text-editor/strings.ts";
import { recordOperations } from "./operations.ts";

/** The archive `archive`, under the name `name`. */
function zipFile(name: string, archive: Uint8Array) {
  return { name, mimeType: "application/zip", buffer: Buffer.from(archive) };
}

/** The display name of every staff member of the tests. */
export const DISPLAY_NAME = "Ani Wijaya";

/** Each language of the interface, with a browser that prefers it. */
export const LANGUAGES = [
  {
    language: "en",
    browserLocale: "en-US",
    strings: {
      ...ENGLISH,
      ...EXAMINATIONS,
      ...ITEM_BANK,
      ...SETTINGS,
      candidates: CANDIDATES,
      csvImport: CSV_IMPORT,
      accessNeeds: ACCESS_NEEDS,
      newTest: NEW_TEST,
      question: QUESTION,
      textEditor: TEXT_EDITOR,
      player: PLAYER,
    },
  },
  {
    language: "id",
    browserLocale: "id-ID",
    strings: {
      ...INDONESIAN,
      ...EXAMINATIONS_IN_INDONESIAN,
      ...ITEM_BANK_IN_INDONESIAN,
      ...SETTINGS_IN_INDONESIAN,
      candidates: CANDIDATES_IN_INDONESIAN,
      csvImport: CSV_IMPORT_IN_INDONESIAN,
      accessNeeds: NEEDS_IN_INDONESIAN,
      newTest: NEW_TEST_IN_INDONESIAN,
      question: QUESTION_IN_INDONESIAN,
      textEditor: TEXT_EDITOR_IN_INDONESIAN,
      player: PLAYER_IN_INDONESIAN,
    },
  },
] as const satisfies readonly {
  readonly language: Language;
  readonly browserLocale: string;
  readonly strings: Strings &
    ExaminationsStrings &
    ItemBankStrings &
    SettingsStrings & {
      readonly candidates: CandidatesStrings;
      readonly csvImport: CsvImportStrings;
      readonly accessNeeds: AccessNeedsStrings;
      readonly newTest: NewTestStrings;
      readonly question: QuestionStrings;
      readonly textEditor: TextEditorStrings;
      /** What the player shows in a preview. */
      readonly player: object;
    };
}[];

/** All that the interface shows in one language. */
export type AllStrings = (typeof LANGUAGES)[number]["strings"];

/** An email address no other test uses. */
export function uniqueEmailAddress(): string {
  return `ani.${crypto.randomUUID()}@example.org`;
}

/**
 * A test whose page makes no request of the API that the published
 * description does not name, and which records from which screen it made
 * each. The staff session it shares with others is of a recent sign-in.
 */
export const test = base.extend<{ apiRequests: ApiRequest[] }>({
  context: async ({ context }, use) => {
    await keepSignInFresh(() =>
      enrolledAdministrator(uniqueEmailAddress(), DISPLAY_NAME),
    );
    await use(context);
  },
  apiRequests: [
    async ({ page }, use, { file }) => {
      recordOperations(page, basename(file));
      // Playwright has the browser hand it the file choosers only while a
      // test listens, and does not wait for the browser's answer: a key
      // pressed just after a test begins to listen may open one that no
      // event tells of. So each page is listened to from its start.
      page.on("filechooser", () => undefined);
      const recorded = recordApiRequests(page);
      await use(recorded);
      expect(undescribedRequests(recorded)).toEqual([]);
    },
    { auto: true },
  ],
});

/** The same, whose browser holds that staff session. */
export const administratorTest = test.extend({
  context: async ({ context }, use) => {
    await context.addCookies([staffSessionForBrowser()]);
    await use(context);
  },
});

/** A day as either language writes it. */
const DAY = [
  "[Tt]oday|[Tt]omorrow|[Yy]esterday|[Hh]ari ini|[Bb]esok|[Kk]emarin",
  String.raw`\w{3},? \d{1,2} \w{3,4}( 2\d{3})?`,
  String.raw`\d{1,2} \w{3,4} 2\d{3}`,
].join("|");

/** A time of it, or of today. */
const MOMENT = String.raw`((${DAY}), )?\d{2}[:.]\d{2}([:.]\d{2})?`;

/**
 * What the screens show of the data of every test of the suite, which share
 * one organisation.
 */
export const DATA = {
  time: new RegExp(`^((${DAY})|${MOMENT}( – ${MOMENT})?)$`),
  duration:
    /^(\d+([.,]\d)? (minutes?|hours?|menit|jam))?( ?\d+ (seconds?|detik))?$/,
  timeLeft: /^\d+:\d{2}:\d{2}$/,
  scopes: /^[a-z]+:[a-z]+(, [a-z]+:[a-z]+)*$/,
  identifier: /^[a-z]{3}_\w{26}(\/versions\/\d+)?$/,
  emailAddress: /^ani\.[0-9a-f-]{36}@example\.org$/,
  /** The tests of the package `content/portable/`. */
  portable: /^Moons of Mars( in order| together)?$/,
  /** The items of `content/portable/` and `content/adaptive/`. */
  imported:
    /^(A moon of Mars(, scored)?|Forbidden accesses|(Largest|Nearest|Ringed) planet)$/,
  /** QTI identifiers, features, elements, and the paths of a package. */
  code: /^((?=\S*[-./\d]|[A-Z]+(,|$))[\w./-]+(, |$))+$/,
  number: /^\d+([.,]\d+)?$/,
  /** The names the tests give staff members and platform credentials. */
  name: /^(Budi Santoso|Citra Lestari|Audited|Moderation|Proctoring)\b.*$/,
  /** The names they give what else they make. */
  made: /^(Mars|Adaptive|Dian|Citra|Eka|Ani|Budi|Year 12)\b.*$/,
  marked: /^[0-9a-f]{8}\b.*$/,
  /** A key that does what a button does, as the button shows it. */
  key: /^(Enter|N)$/,
  /** An access code. */
  accessCode: /^([0-9A-Z]{4} ){2}[0-9A-Z]{4}$/,
} as const;

/** The undecided results of axe-core the screens' tests accept. */
const ACCEPTED_INCOMPLETE: readonly AcceptedIncomplete[] = [
  {
    rule: "color-contrast",
    messageKey: "shortTextContent",
    elements: ["text"],
    holds:
      "The number of a place on a picture is a numeral in text-default on a badge of surface-default, or the reverse, a pair the tests of @provatia/tokens hold to the contrast of text; axe-core measures no text of a drawing, and gives the length of the numeral as the reason.",
  },
];

/**
 * The parts of the screen check that hold of whatever `page` shows, as
 * `checkScreen` of the shared helpers has them, with `data` and the name of
 * the staff member signed in as the test's data.
 */
export async function checkScreen(
  page: Page,
  strings: AllStrings,
  data: readonly (string | RegExp)[] = [],
): Promise<void> {
  // One read before it has come is read again half-way through its arrival,
  // when its text still lacks its contrast.
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await checkShown(page, strings, [DISPLAY_NAME, ...data], ACCEPTED_INCOMPLETE);
}

/** What a page of a list of the API holds. */
export interface PageOf<Value> {
  readonly data: readonly Value[];
}

/** The toast `page` shows. */
export function toastOf(page: Page): Locator {
  return page.locator(".staff-toast");
}

/** A staff member at the keyboard, who uses no pointer. */
export interface Hands {
  readonly heading: Locator;
  readonly main: Locator;
  /** Reaches the button `label` of `within` and presses it. */
  readonly press: (label: string, within?: Locator) => Promise<void>;
  /** Reaches the link `label` of the screen and follows it. */
  readonly follow: (label: string) => Promise<void>;
  /** Reaches what opens the fields called `label` and opens them. */
  readonly open: (label: string) => Promise<void>;
  /** Reaches the field `label` and types `text` in place of what it holds. */
  readonly type: (label: string, text: string) => Promise<void>;
  /** Confirms with the button `label`, once the dialog passes the check. */
  readonly confirm: (label: string) => Promise<void>;
  /** The screen check of what is shown. */
  readonly check: () => Promise<void>;
  /** The row of a list that holds `text`. */
  readonly row: (text: string) => Locator;
  /** Expects the page to say `text`, as of what was done. */
  readonly expectSaid: (text: string) => Promise<void>;
}

/**
 * The languages a question may be written in, as the browser names them on
 * the screen of a new question; none on another screen.
 */
export function languageNames(
  page: Page,
  { question }: { readonly question: QuestionStrings },
): Promise<string[]> {
  return page
    .getByLabel(question.language, { exact: true })
    .locator("option")
    .allTextContents();
}

/**
 * The hands of a staff member on `page`, whose strings are `strings`, and
 * which shows `data` of the test besides {@link DATA}.
 */
export function handsOn(
  page: Page,
  strings: AllStrings,
  data: readonly (string | RegExp)[] = [],
): Hands {
  const main = page.getByRole("main");
  const body = page.locator("body");
  const press = async (label: string, within = body) => {
    await reach(page, within.getByRole("button", { name: label, exact: true }));
    await page.keyboard.press("Enter");
  };
  const check = () =>
    checkScreen(page, strings, [...Object.values(DATA), ...data]);
  return {
    heading: page.getByRole("heading", { level: 1 }),
    main,
    press,
    follow: async (label) => {
      await reach(page, main.getByRole("link", { name: label, exact: true }));
      await page.keyboard.press("Enter");
    },
    open: async (label) => {
      await reach(
        page,
        main.locator("summary", { hasText: new RegExp(`^${label}`) }),
      );
      await page.keyboard.press("Enter");
    },
    type: async (label, text) => {
      await reach(page, page.getByLabel(label, { exact: true }));
      await page.keyboard.press("ControlOrMeta+a");
      await page.keyboard.type(text);
    },
    confirm: async (label) => {
      const dialog = page.getByRole("alertdialog");
      await expect(dialog).toBeVisible();
      await check();
      await press(label, dialog);
      await expect(dialog).toHaveCount(0);
    },
    check,
    row: (text) => main.getByRole("listitem").filter({ hasText: text }),
    expectSaid: async (text) => {
      await expect(toastOf(page)).toContainText(text);
    },
  };
}

/** A package of `content/`, as the file a file chooser is given. */
export function packageFile(name: string): {
  readonly name: string;
  readonly mimeType: string;
  readonly buffer: Buffer;
} {
  return zipFile(
    `${name}.zip`,
    packageArchive(new URL(`../../../../content/${name}/`, import.meta.url)),
  );
}

/** The package of `content/` named `name`, edited as `edits` say. */
export function editedPackageFile(
  name: string,
  edits: readonly PackageEdit[],
): ReturnType<typeof packageFile> {
  return zipFile(`${name}.zip`, editedPackage(name, edits));
}

/** The documents of the examination package, `content/examination`. */
const DOCUMENTS = [
  "test.xml",
  "items/drawing.xml",
  "items/essay.xml",
  "items/larger.xml",
  "items/moons.xml",
];

/**
 * The examination package with `mark` before each title, by which a search
 * finds its content, and in each QTI identifier, since a document whose
 * identifier the item bank holds adds a version to what holds it. `edits`
 * are made besides.
 */
export function markedPackage(
  mark: string,
  edits: readonly PackageEdit[] = [],
): ReturnType<typeof packageFile> {
  return editedPackageFile("examination", [
    ...edits,
    ...DOCUMENTS.flatMap((path) => [
      {
        path,
        from: /(<qti-assessment-(?:test|item)[^>]* title=")/g,
        to: `$1${mark} `,
      },
      {
        path,
        from: /( identifier="examination-)/g,
        to: `$1${mark}-`,
      },
    ]),
  ]);
}

/** A mark no other import of the suite has. */
export function uniqueMark(): string {
  return crypto.randomUUID().slice(0, 8);
}

/**
 * Imports a marked examination package through the API, with the staff
 * session of the setup, edited as `edits` say, and returns its mark.
 */
export async function importMarkedPackage(
  edits: readonly PackageEdit[] = [],
): Promise<string> {
  const mark = uniqueMark();
  await importPackage(new Uint8Array(markedPackage(mark, edits).buffer));
  return mark;
}

/**
 * The edit of the examination package by which its test declares the
 * context variables `declarations`, XML of `qti-context-declaration`, whose
 * values the assessment platform then takes.
 */
export function declaring(declarations: string): PackageEdit {
  return {
    path: "test.xml",
    from: /(<qti-assessment-test[^>]*>)/g,
    to: `$1\n  ${declarations}`,
  };
}

/**
 * The edit of the examination package by which its test declares the outcome
 * `identifier`, whose value the assessment platform gives, as a cohort score.
 */
export function givenOutcome(identifier: string): PackageEdit {
  const score = '<qti-outcome-declaration identifier="SCORE"';
  return {
    path: "test.xml",
    from: score,
    to: `<qti-outcome-declaration identifier="${identifier}" cardinality="single" base-type="float" external-scored="externalMachine"/>${score}`,
  };
}

/**
 * Writes a question of 1 point titled `title`, which its score declares as an
 * imported one may not, and returns its title. The answer B is right.
 */
export async function writeQuestion(
  title = `${uniqueMark()} Which planet is red?`,
): Promise<string> {
  await asStaff("POST", "/v1/questions", {
    kind: "one_answer",
    language: "en",
    text: `<p>${title}</p>`,
    options: [
      { id: "A", text: "Venus" },
      { id: "B", text: "Mars" },
    ],
    right: "B",
  });
  return title;
}

/** What the screens of the test templates show of all, and of `id`. */
export async function templateTexts(id: string): Promise<readonly string[]> {
  const { templates } = await asStaff<TestTemplates>(
    "GET",
    "/v1/test-templates",
  );
  const { parts, estimated_scores: scores } = await asStaff<TestTemplate>(
    "GET",
    `/v1/test-templates/${id}`,
  );
  return [
    ...templates.flatMap(({ name, description }) => [
      ...Object.values(name),
      ...Object.values(description),
    ]),
    ...parts.flatMap(({ title, sections }) => [
      title,
      ...sections.map((section) => section.title),
    ]),
    scores.map((label) => label.replace(/, perkiraan.*$/, "")).join(", "),
  ];
}

/** Registers `count` candidates marked with `mark`. */
export async function registerMarked(
  mark: string,
  count: number,
): Promise<readonly CandidateRecord[]> {
  const records: CandidateRecord[] = [];
  for (let number = 1; number <= count; number += 1) {
    records.push(
      await asStaff<CandidateRecord>("POST", "/v1/candidate-records", {
        name: `Dian ${mark} ${String(number)}`,
        reference: `${mark}-${String(number)}`,
      }),
    );
  }
  return records;
}

/** Makes the group "Year 12", marked with `mark`, of `members`. */
export async function groupMarked(
  mark: string,
  members: readonly CandidateRecord[],
): Promise<Group> {
  const group = await asStaff<Group>("POST", "/v1/groups", {
    name: `Year 12 ${mark}`,
  });
  await asStaff("POST", `/v1/groups/${group.id}/members`, {
    candidate_records: members.map(({ id }) => id),
  });
  return group;
}

/**
 * The test of the item bank titled `title`, which the marks of the tests
 * make the only one whose title holds it.
 */
export async function testTitled(title: string): Promise<Test> {
  const { data } = await asStaff<{ readonly data: readonly Test[] }>(
    "GET",
    `/v1/tests?${new URLSearchParams({ title }).toString()}`,
  );
  const found = data.find((each) => each.title === title);
  if (found === undefined) {
    throw new Error(`the item bank holds no test titled ${title}`);
  }
  return found;
}

/** A draft examination of `offered` made through the API, with `settings`. */
export function createDraft(
  offered: Test,
  settings: Readonly<Record<string, unknown>> = {},
): Promise<Examination> {
  return asStaff("POST", "/v1/examinations", {
    title: `Mars, ${uniqueMark()}`,
    test: offered.id,
    test_version: offered.version,
    opens_at: new Date(Date.now() - 600_000).toISOString(),
    closes_at: new Date(Date.now() + 7_200_000).toISOString(),
    attempt_limit: 1,
    candidates_read: "score",
    ...settings,
  });
}

/**
 * A draft examination of the test of the examination package marked `mark`,
 * made through the API, with `settings`.
 */
export async function markedDraft(
  mark: string,
  settings: Parameters<typeof createDraft>[1] = {},
): Promise<Examination> {
  return createDraft(await testTitled(`${mark} Mars examination`), settings);
}

/** A published examination, whose entries no one has entered. */
interface PublishedExamination {
  readonly id: string;
  readonly title: string;
  readonly candidates: readonly CandidateRecord[];
  /** The access code of each entry, in the order of the candidates. */
  readonly codes: readonly DisclosedAccessCode[];
}

/**
 * An examination of the examination package marked `mark`, with `settings`,
 * published through the API with `count` candidates.
 */
export async function publishedExamination(
  mark: string,
  count: number,
  settings: Parameters<typeof createDraft>[1] = {},
): Promise<PublishedExamination> {
  const candidates = await registerMarked(mark, count);
  const { id, title } = await markedDraft(mark, settings);
  const path = `/v1/examinations/${id}`;
  await asStaff("POST", `${path}/entries`, {
    candidate_records: candidates.map((candidate) => candidate.id),
  });
  await asStaff("POST", `${path}/publication`);
  const { data } = await asStaff<{
    readonly data: readonly DisclosedAccessCode[];
  }>("GET", `${path}/access-codes`);
  // In order of reference, as the candidates are.
  const codes = data.toSorted((one, other) =>
    (one.reference ?? "") < (other.reference ?? "") ? -1 : 1,
  );
  return { id, title, candidates, codes };
}

/**
 * The candidate of `code` enters the examination `id`, is admitted, gives
 * `responses` as `answerAndEnd` takes them, and ends their attempt.
 */
export async function sitExamination(
  publicUrl: string,
  id: string,
  code: DisclosedAccessCode | undefined,
  responses: Parameters<typeof answerAndEnd>[2],
): Promise<void> {
  const token = await enter(publicUrl, code?.access_code ?? "");
  await asStaff(
    "POST",
    `/v1/examinations/${id}/entries/${code?.entry ?? ""}/admission`,
  );
  await answerAndEnd(publicUrl, token, responses);
}

/** Waits until `count` entries of the examination `id` are completed. */
export async function untilCompleted(id: string, count: number): Promise<void> {
  await expect
    .poll(async () => {
      const { data } = await asStaff<{ readonly data: readonly Entry[] }>(
        "GET",
        `/v1/examinations/${id}/entries?state=completed`,
      );
      return data.length;
    })
    .toBe(count);
}

/**
 * Takes the next essay to mark of the examination `id`, once the kernel has
 * told of one, and returns the identifier of the response.
 */
export async function takeEssay(id: string): Promise<string> {
  let taken: TakenResponse | undefined;
  await expect
    .poll(async () => {
      taken = await asStaff<TakenResponse>(
        "POST",
        `/v1/examinations/${id}/items/ESSAY/next-response`,
      ).catch(() => undefined);
      return taken;
    })
    .toBeDefined();
  return taken?.id ?? "";
}

/** The same, which it gives the mark 4 of 5. */
export async function markEssay(id: string): Promise<string> {
  const response = await takeEssay(id);
  await asStaff("POST", `/v1/responses/${response}/marks`, {
    values: { SCORE: 4 },
  });
  return response;
}

/** A staff member of the role `role`, invited through the API and enrolled. */
export async function enrolledMember(
  role: StaffMember["roles"][number],
): Promise<Enrolled & { readonly id: string }> {
  const emailAddress = uniqueEmailAddress();
  const { invitation_link: link, staff_member: member } =
    await asStaff<InvitedStaffMember>("POST", "/v1/staff-members", {
      email_address: emailAddress,
      display_name: DISPLAY_NAME,
      roles: [role],
    });
  const enrolled = await enrollWithLink(new URL(link ?? ""), emailAddress);
  return { id: member.id, ...enrolled };
}

/**
 * Signs `enrolled` in at `origin`, and gives the browser of `page` their
 * staff session in the place of any it holds.
 */
export async function signInAs(
  page: Page,
  origin: string,
  enrolled: Enrolled,
): Promise<void> {
  const cookie = await staffSessionCookie(origin, enrolled);
  await page.context().addCookies([staffSessionForBrowser(cookie)]);
}
