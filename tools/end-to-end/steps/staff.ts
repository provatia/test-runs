/**
 * The parts of the staff members in an examination, each done on the
 * screens of the staff interface, in English.
 */
import { expect, type Locator, type Page } from "@playwright/test";
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import { codeAt, stepAt } from "@provatia/platform-testing/authenticator";
import { PASSWORD } from "@provatia/platform-testing/staff-members";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as NEEDS } from "@provatia/staff-interface/strings/access-needs";
import { ENGLISH as CANDIDATES } from "@provatia/staff-interface/strings/candidates";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as ITEM_BANK } from "@provatia/staff-interface/strings/item-bank";
import { ENGLISH as SETTINGS } from "@provatia/staff-interface/strings/settings";

const { roleNames: ROLES } = WORDS;

/** The role of a staff member, as the API names it. */
export type RoleName = keyof typeof ROLES;

/** A candidate, as a file of candidate records names them. */
export interface Candidate {
  readonly name: string;
  readonly reference: string;
}

/** What the essay of the assembled test, its second item, is called. */
export const ESSAY = EXAMINATIONS.marking.question(2);

/**
 * Presses the button `name` within `screen` once it is enabled: Playwright
 * waits for that before a click, and before a key it does not.
 */
export async function press(
  screen: Page | Locator,
  name: string,
): Promise<void> {
  const button = screen.getByRole("button", { name, exact: true });
  await expect(button).toBeEnabled();
  await button.press("Enter");
}

/** Fills the field `name` of `page` with `value`. */
async function fill(
  page: Page,
  name: string,
  value: string | number,
): Promise<void> {
  await page.getByRole("textbox", { name, exact: true }).fill(String(value));
}

/** Marks the choice `name` of `page`. */
async function check(
  page: Page,
  role: "checkbox" | "radio",
  name: string,
): Promise<void> {
  await page.getByRole(role, { name, exact: true }).check();
}

/** Expects `page` to say `text` of what was done. */
async function expectSaid(page: Page, text: string): Promise<void> {
  await expect(page.locator(".staff-toast")).toContainText(text);
}

/**
 * Confirms the action `name` in the dialog `page` asks about it in, which
 * ignores a click in its first half second, and no key.
 */
export async function confirm(page: Page, name: string): Promise<void> {
  await press(page.getByRole("alertdialog"), name);
}

/**
 * The administrator adds the staff member `name` of the role `role`;
 * returns the invitation link, which the screen shows once.
 */
async function inviteStaffMember(
  administrator: Page,
  {
    name,
    emailAddress,
    role,
  }: {
    readonly name: string;
    readonly emailAddress: string;
    readonly role: RoleName;
  },
): Promise<string> {
  await administrator.goto("/settings/staff-members/new");
  await administrator
    .getByRole("textbox", { name: SETTINGS.staffMembers.name })
    .fill(name);
  await administrator
    .getByRole("textbox", { name: SETTINGS.staffMembers.emailAddress })
    .fill(emailAddress);
  await administrator.getByRole("checkbox", { name: ROLES[role] }).press(" ");
  await press(administrator, SETTINGS.staffMembers.submit);
  await expect(administrator.getByRole("heading", { level: 1 })).toHaveText(
    SETTINGS.staffMembers.addedTitle(name),
  );
  return (await administrator.locator("main code").textContent()) ?? "";
}

/**
 * A staff member opens their invitation `link`, sets a password, and enrols
 * in two-step verification, which signs them in.
 */
export async function joinStaff(page: Page, link: string): Promise<void> {
  await page.goto(link);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const key = (await page.locator(".staff-key code").textContent()) ?? "";
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expect(page.locator('header a[href="/account"]')).toBeVisible();
}

/**
 * The administrator invites a staff member of each of `roles`, whose
 * addresses `mark` sets apart from those of another run, who accept and
 * sign in side by side; returns their pages.
 */
export async function signInStaff<Roles extends readonly RoleName[]>(
  administrator: Page,
  roles: Roles,
  open: () => Promise<Page>,
  mark: string,
): Promise<{ [Place in keyof Roles]: Page }> {
  const links: string[] = [];
  for (const [place, role] of roles.entries()) {
    const emailAddress = `${role}.${String(place)}.${mark}@example.org`;
    const name = `${ROLES[role]} ${String(place)}`;
    links.push(
      await inviteStaffMember(administrator, { name, emailAddress, role }),
    );
  }
  return (await Promise.all(
    links.map(async (link) => {
      const page = await open();
      await joinStaff(page, link);
      return page;
    }),
  )) as { [Place in keyof Roles]: Page };
}

/**
 * The author imports the package of the directory `directory`, and sees the
 * item bank list `title`, which it holds.
 */
export async function importPackage(
  author: Page,
  directory: URL,
  title: string,
): Promise<void> {
  await author.goto("/item-bank/import");
  await author.locator("input[type=file]").setInputFiles({
    name: "package.zip",
    mimeType: "application/zip",
    buffer: Buffer.from(packageArchive(directory)),
  });
  await press(author, WORDS.files.import);
  // The screen says that a large package takes some minutes, and the
  // reference simulations import side by side.
  await expect(
    author.getByRole("link", { name: title, exact: true }),
  ).toBeVisible({ timeout: 180_000 });
}

/**
 * Has the score of the test that `author` assembles be its points, in the
 * settings of the test, which this opens.
 */
export async function scoreInPoints(author: Page): Promise<void> {
  await author
    .locator("summary", { hasText: ITEM_BANK.assembly.testSettings })
    .press("Enter");
  await author
    .getByRole("radio", { name: ITEM_BANK.assembly.scoreScales.points.label })
    .press(" ");
}

/**
 * The author imports the examination package, and assembles the test
 * `title` of its item on the moons of Mars and its essay, in that order,
 * which a candidate passes with 5 points, and reads the scores of by topic.
 */
export async function prepareTest(author: Page, title: string): Promise<void> {
  const { assembly } = ITEM_BANK;
  await importPackage(
    author,
    new URL("../../../content/examination/", import.meta.url),
    "Red planet, essay",
  );

  await author.goto("/item-bank/assembly");
  await author.getByRole("textbox", { name: assembly.title }).fill(title);
  const picker = author.getByRole("group", {
    name: assembly.pickerTitle(assembly.thisTest),
  });
  for (const item of ["Moons of Mars", "Red planet, essay"]) {
    await picker
      .getByRole("searchbox", { name: WORDS.content.titleContains })
      .fill(item);
    await expect(picker.getByRole("listitem")).toHaveCount(1);
    await picker.getByRole("button", { name: assembly.addItem(item) }).click();
    await expect(
      author.getByText(assembly.added(item), { exact: true }),
    ).toBeAttached();
  }
  await author
    .getByRole("textbox", { name: assembly.timeLimit, exact: true })
    .fill("30");
  // An item of the package states no maximum, which a score out of 100 needs.
  await scoreInPoints(author);
  await author
    .getByRole("textbox", { name: assembly.passScore, exact: true })
    .fill("5");
  await author.getByRole("radio", { name: assembly.scoresOf.topic }).press(" ");
  await press(author, assembly.submitNew);
  await expect(author.getByRole("heading", { level: 1 })).toHaveText(title);
}

/** The invigilator enters a list of `candidates`, in the group `group`. */
export async function importCandidates(
  invigilator: Page,
  candidates: readonly Candidate[],
  group: string,
): Promise<void> {
  const rows = candidates.map(
    ({ name, reference }) => `${reference},${name},${group}`,
  );
  await invigilator.goto("/candidates/import");
  await invigilator.locator("input[type=file]").setInputFiles({
    name: "candidates.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(["Number,Name,Groups", ...rows, ""].join("\n")),
  });
  await press(invigilator, CANDIDATES.import(candidates.length));
  await expectSaid(invigilator, CANDIDATES.imported.created(candidates.length));
}

/** Opens the record of `candidate` from the list of candidates. */
async function openRecord(
  invigilator: Page,
  { name, reference }: Candidate,
): Promise<void> {
  await invigilator.goto("/candidates");
  await invigilator.getByLabel(CANDIDATES.startsWith).fill(reference);
  const list = invigilator.getByRole("list", { name: WORDS.areas.candidates });
  await expect(list.getByRole("listitem")).toHaveCount(1);
  await list.getByRole("link", { name }).press("Enter");
}

/** Gives `candidate` the access needs of the PNP document `document`. */
export async function giveAccessNeeds(
  invigilator: Page,
  candidate: Candidate,
  document: string,
): Promise<void> {
  await openRecord(invigilator, candidate);
  await invigilator
    .locator("summary", { hasText: NEEDS.document })
    .press("Enter");
  await invigilator.locator("input[type=file][accept*=xml]").setInputFiles({
    name: "needs.xml",
    mimeType: "application/xml",
    buffer: Buffer.from(document),
  });
  await press(invigilator, NEEDS.addDocument);
  await expectSaid(invigilator, NEEDS.saved);
}

/**
 * The invigilator gives `candidate` half as much time again, text of 24
 * points, and breaks, in the form of the access needs.
 */
export async function stateAccessNeeds(
  invigilator: Page,
  candidate: Candidate,
): Promise<void> {
  await openRecord(invigilator, candidate);
  await invigilator
    .locator("summary", { hasText: NEEDS.change })
    .press("Enter");
  await invigilator.getByLabel(NEEDS.time).selectOption(NEEDS.times.half);
  await invigilator
    .getByRole("checkbox", { name: NEEDS.breaks })
    .press("Space");
  await invigilator
    .getByRole("checkbox", { name: NEEDS.supports["text-appearance"].label })
    .press("Space");
  await invigilator.getByLabel(NEEDS.fontSize).fill("24");
  await press(invigilator, NEEDS.save);
  await expectSaid(invigilator, NEEDS.saved);
  await expect(
    invigilator.getByText("Half as much time again, breaks, larger text"),
  ).toBeVisible();
}

/** The blanks of the sentence that creates an examination, in their order. */
const BLANKS = ["test", "takers", "day", "time", "length"] as const;

/** The blank `blank` of the sentence on `page`. */
export function blankOf(page: Page, blank: (typeof BLANKS)[number]): Locator {
  return page
    .locator(".staff-sentence .provatia-blank")
    .nth(BLANKS.indexOf(blank));
}

/**
 * Has the sentence on `page` open the examination at once, for 2 hours, with
 * the keyboard.
 */
export async function openNow(page: Page): Promise<void> {
  for (const [blank, chosen] of [
    ["day", "Today"],
    ["time", EXAMINATIONS.examinations.now],
    ["length", "2 hours"],
  ] as const) {
    await blankOf(page, blank).press("Enter");
    await press(page, chosen);
  }
}

/** What an examination sets for its candidates, where not as a new one does. */
export interface ExaminationSettings {
  /** Whether a candidate is admitted as they enter their access code. */
  readonly admitsByCode?: boolean;
  /** Whether a candidate's end waits until every question is answered. */
  readonly endWaits?: boolean;
  /** The minutes left when a candidate is warned, where not 5. */
  readonly warningMinutes?: number;
  /** Whether every candidate may turn on contrast, larger text, and notes. */
  readonly offersSupports?: boolean;
  /** The minutes the start code changes after, where it has one. */
  readonly startCodeMinutes?: number;
  /** What candidates check before Start, where anything. */
  readonly deviceCheck?: "sound" | "sound_and_microphone";
  /** The minutes the breaks of a candidate may take, where limited. */
  readonly breakMinutes?: number;
  /** How many people mark each response. */
  readonly markers?: 1 | 2;
}

/**
 * The invigilator completes the sentence that gives the test `test` to the
 * group `group`, open at once for 2 hours, and chooses its settings: two
 * markers of each essay unless they say one, whose marks may differ by 1, and
 * the higher counts. Returns the identifier of the examination, `title`.
 */
export async function createExamination(
  invigilator: Page,
  {
    title,
    test,
    group,
    admitsByCode = false,
    endWaits = false,
    warningMinutes,
    offersSupports = false,
    startCodeMinutes,
    deviceCheck,
    breakMinutes,
    markers = 2,
  }: ExaminationSettings & {
    readonly title: string;
    readonly test: string;
    readonly group: string;
  },
): Promise<string> {
  const { examinations: words } = EXAMINATIONS;
  await invigilator.goto("/examinations/new");
  await blankOf(invigilator, "test").click();
  const search = invigilator.getByRole("searchbox", { name: words.findTest });
  await search.fill(test);
  // Enter asks for the list at once. An option of the one before becomes the
  // option at its place in this one, so none is sought until this one is there,
  // and a click on what has just come in another's place does nothing.
  await search.press("Enter");
  await expect(invigilator.locator(".staff-options")).toHaveAttribute(
    "aria-busy",
    "false",
  );
  // Under its title, an option says who made the test, and when.
  await invigilator
    .getByRole("button")
    .filter({ has: invigilator.getByText(test, { exact: true }) })
    .press("Enter");
  await blankOf(invigilator, "takers").click();
  await check(invigilator, "checkbox", group);
  await invigilator.keyboard.press("Escape");
  await openNow(invigilator);

  await invigilator.locator("summary", { hasText: words.moreSettings }).click();
  await fill(invigilator, words.title, title);
  if (admitsByCode) {
    await check(invigilator, "radio", words.admissions.automatic);
  }
  if (startCodeMinutes !== undefined) {
    await fill(invigilator, words.startCodeMinutes, startCodeMinutes);
  }
  if (breakMinutes !== undefined) {
    await fill(invigilator, words.breakMinutes, breakMinutes);
  }
  // A test that plays or records proposes a check of its own.
  await check(invigilator, "radio", words.deviceChecks[deviceCheck ?? "none"]);
  if (warningMinutes !== undefined) {
    await fill(invigilator, words.warningMinutes, warningMinutes);
  }
  if (offersSupports) {
    await invigilator
      .locator("summary", { hasText: NEEDS.more(0) })
      .press("Enter");
    for (const support of [
      "high-contrast",
      "text-appearance",
      "note-taking-on-screen",
    ] as const) {
      await check(invigilator, "checkbox", NEEDS.supports[support].label);
    }
  }
  if (endWaits) {
    await check(invigilator, "checkbox", words.endWaits);
  }
  if (markers === 2) {
    await check(invigilator, "radio", words.twoMarkers);
    await fill(invigilator, words.tolerance, 1);
    await invigilator
      .getByRole("combobox", { name: words.resolution })
      .selectOption({ label: words.resolutions.higher });
  }
  await press(invigilator, words.submitCreate);
  await expect(invigilator.getByRole("heading", { level: 1 })).toHaveText(
    title,
  );
  return new URL(invigilator.url()).pathname.split("/").at(-1) ?? "";
}

/** What the candidates of an examination read of its results, and when. */
export interface ResultSettings {
  /** Whether each result is released as its attempt ends. */
  readonly atCompletion?: boolean | undefined;
  /** When candidates read their answers and the solutions, where they do. */
  readonly solutions?: "at_close" | "at_completion" | undefined;
  /** Whether a candidate may cancel their result. */
  readonly mayCancel?: boolean | undefined;
  /** How the entries are ranked, and whether candidates read their rank. */
  readonly rank?:
    | {
        readonly outcomes: readonly string[];
        readonly isRead: boolean;
        readonly cut?: {
          readonly places: number;
          readonly multiple: number;
          readonly label: string;
          readonly eligible?: string;
        };
      }
    | undefined;
  /** Whether it has a score board. */
  readonly scoreBoard?: boolean | undefined;
  /** Whether a score report is issued of each final result. */
  readonly scoreReports?: boolean | undefined;
}

/** Chooses, on the settings of the draft `examination`, those of its results. */
export async function chooseResults(
  manager: Page,
  examination: string,
  {
    atCompletion = false,
    solutions,
    mayCancel = false,
    rank,
    scoreBoard = false,
    scoreReports = false,
  }: ResultSettings,
): Promise<void> {
  const { examinations: words } = EXAMINATIONS;
  const choose = (name: string, option: string | { readonly label: string }) =>
    manager.getByRole("combobox", { name }).selectOption(option);
  await manager.goto(`/examinations/${examination}/settings`);
  if (atCompletion) {
    await check(manager, "radio", words.releasedWhen.at_completion);
  }
  if (solutions !== undefined) {
    const label = words.reads.score_responses_and_solutions;
    await choose(words.candidatesRead, { label });
    if (atCompletion) {
      await check(manager, "radio", words.solutionsWhen[solutions]);
    }
  }
  if (mayCancel) {
    await check(manager, "checkbox", words.mayCancel);
  }
  for (const outcome of rank?.outcomes ?? []) {
    await choose(words.rankOutcome, outcome);
    await press(manager, words.addToRank);
  }
  if (rank?.isRead === true) {
    await check(manager, "checkbox", words.rankShown);
  }
  if (rank?.cut !== undefined) {
    const { places, multiple, label, eligible } = rank.cut;
    await check(manager, "checkbox", words.cut);
    await fill(manager, words.cutPlaces, places);
    await fill(manager, words.cutMultiple, multiple);
    await fill(manager, words.cutLabel, label);
    if (eligible !== undefined) {
      await choose(words.cutEligible, eligible);
    }
  }
  if (scoreBoard) {
    await check(manager, "checkbox", words.boardShown);
  }
  if (scoreReports) {
    await check(manager, "checkbox", words.reportsIssued);
  }
  await press(manager, WORDS.save);
  await expectSaid(manager, WORDS.saved);
}

/** What the test of an examination needs of one candidate. */
export interface Needed {
  /** The titles of the parts they chose. */
  readonly parts?: readonly string[];
  /** Their scores from elsewhere, each by its label. */
  readonly scores?: Readonly<Record<string, string>>;
}

/**
 * Enters the `parts` and the `scores` of `candidate`, who is entered in the
 * examination `examination`, on the screen of the candidate there.
 */
export async function giveNeeded(
  manager: Page,
  examination: string,
  candidate: Candidate,
  { parts = [], scores = {} }: Needed,
): Promise<void> {
  await manager.goto(`/examinations/${examination}/candidates`);
  await manager
    .getByRole("link", { name: candidate.name, exact: true })
    .press("Enter");
  for (const part of parts) {
    await manager
      .getByRole("checkbox", { name: part, exact: true })
      .press("Space");
  }
  for (const [label, score] of Object.entries(scores)) {
    await manager.getByRole("textbox", { name: label }).fill(score);
  }
  await press(manager, WORDS.save);
  await expectSaid(
    manager,
    EXAMINATIONS.examinations.contextSaved(candidate.name),
  );
}

/**
 * The invigilator publishes the examination shown, of `count` candidates,
 * and opens its access codes; returns the code of each, by their reference.
 */
export async function publish(
  invigilator: Page,
  count: number,
): Promise<ReadonlyMap<string, string>> {
  const label = EXAMINATIONS.examinations.publish(count);
  const said = EXAMINATIONS.examinations.isPublished;
  await press(invigilator, label);
  // A draft that shares questions with another examination is published
  // once the staff member confirms it, having been told which.
  const confirmation = invigilator.getByRole("alertdialog");
  await expect(
    invigilator.locator(".staff-toast", { hasText: said }).or(confirmation),
  ).toBeVisible();
  if (await confirmation.isVisible()) {
    await confirm(invigilator, label);
  }
  await expectSaid(invigilator, said);
  await invigilator
    .getByRole("link", {
      name: EXAMINATIONS.examinations.accessCodes,
      exact: true,
    })
    .click();
  const rows = invigilator
    .getByRole("list", { name: EXAMINATIONS.examinations.accessCodes })
    .getByRole("listitem");
  await expect(rows).toHaveCount(count);
  const codes = new Map<string, string>();
  for (const row of await rows.all()) {
    const note = await row.locator(".provatia-row-note").textContent();
    // The groups of the candidate stand behind the reference.
    const [reference = ""] = note?.split(", ") ?? [];
    codes.set(reference, (await row.locator("code").textContent()) ?? "");
  }
  return codes;
}

/** The heading of the invigilation screen says that nobody needs anyone. */
async function expectNobodyWaiting(invigilator: Page): Promise<void> {
  await expect(invigilator.getByRole("heading", { level: 1 })).not.toHaveText(
    EXAMINATIONS.invigilation.needYou(1).join(" "),
  );
}

/** The invigilator admits `candidate`, who alone waits. */
export async function admit(
  invigilator: Page,
  { name, reference }: Candidate,
): Promise<void> {
  await press(
    invigilator,
    `${EXAMINATIONS.invigilation.admit} ${name}, ${reference}`,
  );
  await expectNobodyWaiting(invigilator);
}

/**
 * The invigilator finds the candidate `name` on a break, whom nobody needs
 * to see to, reads how long it has lasted, and goes back to the
 * invigilation screen.
 */
export async function observeBreak(
  invigilator: Page,
  name: string,
): Promise<void> {
  const row = invigilator
    .getByRole("list", { name: EXAMINATIONS.invigilation.everyone })
    .getByRole("listitem")
    .filter({ hasText: name });
  await expect(row).toContainText(EXAMINATIONS.invigilation.onBreak);
  await expectNobodyWaiting(invigilator);
  await row.getByRole("link", { name }).click();
  await expect(
    invigilator.getByRole("button", {
      name: EXAMINATIONS.invigilation.endBreak,
    }),
  ).toBeVisible();
  await expect(
    invigilator
      .getByRole("list", { name: EXAMINATIONS.incidents.entryRecord })
      .getByRole("listitem")
      .filter({ hasText: EXAMINATIONS.incidents.pauses.break.suspended }),
  ).toHaveCount(1);
  await invigilator
    .getByRole("link", { name: EXAMINATIONS.invigilation.title })
    .click();
}

/**
 * The report of the closed examination `id` says once that the candidate
 * `name` took a break, and that they ended it themselves.
 */
export async function readBreak(
  administrator: Page,
  id: string,
  name: string,
): Promise<void> {
  await administrator.goto(`/examinations/${id}/report`);
  const breaks = administrator.getByRole("row").filter({
    hasText: EXAMINATIONS.report.happened("break.taken", [name], ""),
  });
  await expect(breaks).toHaveCount(1);
  await expect(breaks).toContainText(
    EXAMINATIONS.report.breakEnd.byCandidate("").split(" at ")[0] ?? "",
  );
}

/**
 * The invigilator writes down `text` of the candidate `name` on the screen
 * of their entry, and goes back to the invigilation screen.
 */
export async function recordIncident(
  invigilator: Page,
  name: string,
  text: string,
): Promise<void> {
  await invigilator
    .getByRole("list", { name: EXAMINATIONS.invigilation.everyone })
    .getByRole("link", { name })
    .click();
  await invigilator
    .getByRole("textbox", { name: EXAMINATIONS.incidents.text })
    .fill(text);
  await press(invigilator, EXAMINATIONS.incidents.record);
  await expectSaid(invigilator, EXAMINATIONS.incidents.recorded);
  await expect(
    invigilator
      .getByRole("list", { name: EXAMINATIONS.incidents.entryRecord })
      .getByRole("listitem")
      .filter({ hasText: text }),
  ).toHaveCount(1);
  await invigilator
    .getByRole("link", { name: EXAMINATIONS.invigilation.title })
    .click();
}

/** Waits until `count` responses of the examination `title` are to be marked. */
async function awaitResponses(
  marker: Page,
  title: string,
  count: number,
): Promise<void> {
  await expect(async () => {
    await marker.goto("/");
    await expect(
      marker.getByRole("listitem").filter({ hasText: title }),
    ).toContainText(EXAMINATIONS.examinations.toMark(count), {
      timeout: 1_000,
    });
  }).toPass({ timeout: 30_000 });
}

/**
 * Takes a response of the examination `title`, once `count` are to be marked.
 */
export async function openMarking(
  marker: Page,
  title: string,
  count: number,
): Promise<void> {
  await awaitResponses(marker, title, count);
  await marker
    .getByRole("button", {
      name: EXAMINATIONS.examinations.ofExamination(
        EXAMINATIONS.examinations.mark,
        title,
      ),
    })
    .click();
  // The address is that of the first response, which its mark then leaves.
  await marker.waitForURL(/\/marking\/[^/]+\/[^/]+$/);
}

/**
 * The marker gives each essay of the examination, in the order they are
 * given them, the mark `marks` holds for its text, with two keys.
 */
export async function markEssays(
  marker: Page,
  marks: ReadonlyMap<string, number>,
): Promise<void> {
  const essay = marker.getByRole("group", { name: "Why is Mars red?" });
  const left = new Map(marks);
  while (left.size > 0) {
    // The essay marked last stays on the page until the next one comes.
    let text = "";
    await expect
      .poll(async () => {
        text = (await essay.textContent())?.trim() ?? "";
        return left.has(text);
      })
      .toBe(true);
    const mark = String(left.get(text));
    left.delete(text);
    const response = marker.url();
    await marker.keyboard.press(mark);
    await marker.keyboard.press("Enter");
    await expectSaid(marker, EXAMINATIONS.marking.recorded(mark));
    await marker.waitForURL((url) => url.href !== response);
  }
}

/**
 * On the list of the questions of an examination, the marker gives the one
 * response of each of `questions` the marks `marks`, one for each of its
 * scores, each with two keys; the last returns to that list.
 */
export async function markListed(
  marker: Page,
  questions: readonly string[],
  ...marks: readonly number[]
): Promise<void> {
  for (const question of questions) {
    await marker.waitForURL(/\/marking$/);
    await marker
      .getByRole("button", {
        name: EXAMINATIONS.marking.ofItem(
          EXAMINATIONS.marking.takes.mark,
          question,
        ),
        exact: true,
      })
      .click();
    await marker.waitForURL(/\/marking\/[^/]+\/[^/]+$/);
    await expect(marker.getByText(EXAMINATIONS.marking.keysOn)).toBeVisible();
    for (const mark of marks) {
      await marker.keyboard.press(String(mark));
      await marker.keyboard.press("Enter");
    }
    await expectSaid(marker, EXAMINATIONS.marking.recorded(marks.join(" + ")));
  }
  await marker.waitForURL(/\/marking$/);
}

/**
 * Opens the list of the questions of the examination `title`, once `count`
 * responses to them are to be marked.
 */
export async function listMarking(
  marker: Page,
  title: string,
  count: number,
): Promise<void> {
  await awaitResponses(marker, title, count);
  await marker
    .getByRole("button", {
      name: EXAMINATIONS.examinations.ofExamination(
        EXAMINATIONS.examinations.mark,
        title,
      ),
    })
    .click();
}

/**
 * The marker gives the one response of each of the `questions` of the
 * examination `title`, named as its list of questions names them, the marks
 * `marks`, as {@link markListed}.
 */
export async function markEachQuestion(
  marker: Page,
  title: string,
  questions: readonly string[],
  ...marks: readonly number[]
): Promise<void> {
  await listMarking(marker, title, questions.length);
  await markListed(marker, questions, ...marks);
}

/**
 * The administrator closes the examination `id`, whose results are then to
 * be released, or `released` already.
 */
export async function closeExamination(
  administrator: Page,
  id: string,
  released = false,
): Promise<void> {
  await administrator.goto(`/examinations/${id}`);
  await press(administrator, WORDS.more);
  await press(administrator, EXAMINATIONS.examinations.close);
  await confirm(administrator, EXAMINATIONS.examinations.close);
  if (released) {
    await expectSaid(
      administrator,
      EXAMINATIONS.examinations.isClosed("").trim(),
    );
  } else {
    await expect(
      administrator.getByRole("link", {
        name: EXAMINATIONS.examinations.lookAndRelease,
      }),
      // Cohort scores may take 60 seconds, and the page looks every 10.
    ).toBeVisible({ timeout: 70_000 });
  }
}

/** Releases `count` results with the button that names them. */
async function release(administrator: Page, count: number): Promise<void> {
  const { release: named, releasedNow } = EXAMINATIONS.results;
  await press(administrator, named(count));
  await confirm(administrator, named(count));
  await expectSaid(administrator, releasedNow(count));
}

/** The administrator releases the results of the candidates `names` alone. */
export async function releaseChosen(
  administrator: Page,
  id: string,
  names: readonly string[],
): Promise<void> {
  await administrator.goto(`/examinations/${id}/results`);
  await press(administrator, WORDS.more);
  await press(administrator, EXAMINATIONS.results.releaseSome);
  await press(administrator, EXAMINATIONS.results.chooseNobody);
  for (const name of names) {
    await check(administrator, "checkbox", EXAMINATIONS.results.choose(name));
  }
  await release(administrator, names.length);
}

/**
 * Has `manager` give the draft `examination` the cohort scores of the file at
 * `path`, from the link of its results settings to their screen.
 */
export async function stateCohortScores(
  manager: Page,
  examination: string,
  path: string,
): Promise<void> {
  await manager.goto(`/examinations/${examination}/settings`);
  await manager
    .getByRole("link", { name: EXAMINATIONS.examinations.changeCohortScores })
    .click();
  await manager.locator("input[type=file]").setInputFiles(path);
  await press(manager, EXAMINATIONS.results.cohort.use);
  await expectSaid(manager, WORDS.saved);
}

/**
 * The administrator releases the `count` results of the closed examination
 * `id` once their cohort scores are computed, which the close makes due.
 */
export async function releaseOnceScored(
  administrator: Page,
  id: string,
  count: number,
): Promise<void> {
  await expect(async () => {
    await administrator.goto(`/examinations/${id}/results`);
    await expect(
      administrator.getByRole("button", {
        name: EXAMINATIONS.results.release(count),
      }),
    ).toBeVisible({ timeout: 2_000 });
  }).toPass({ timeout: 60_000 });
  await release(administrator, count);
}

/**
 * The administrator releases the `count` results that a release of others held
 * back, where none but these is left.
 */
export async function releaseHeld(
  administrator: Page,
  id: string,
  count: number,
): Promise<void> {
  await administrator.goto(`/examinations/${id}/results`);
  await press(administrator, WORDS.more);
  await press(administrator, EXAMINATIONS.results.releaseSome);
  await press(administrator, EXAMINATIONS.results.chooseEveryone);
  await release(administrator, count);
}

/** The administrator releases the `count` results that wait for it. */
export async function releaseOthers(
  administrator: Page,
  id: string,
  count: number,
): Promise<void> {
  await administrator.goto(`/examinations/${id}/results`);
  await release(administrator, count);
}

/**
 * The administrator opens the result of the candidate `name` in the
 * examination `id`, and corrects the score of their essay to `score` for
 * `reason`.
 */
export async function correctEssay(
  administrator: Page,
  id: string,
  {
    name,
    score,
    reason,
  }: {
    readonly name: string;
    readonly score: number;
    readonly reason: string;
  },
): Promise<void> {
  await administrator.goto(`/examinations/${id}/results`);
  await administrator.getByRole("link", { name }).click();
  await administrator.locator("summary", { hasText: ESSAY }).press("Enter");
  await administrator
    .getByRole("link", { name: EXAMINATIONS.results.correctionOf(ESSAY) })
    .click();
  await administrator
    .getByRole("textbox", { name: EXAMINATIONS.results.correctedValue })
    .fill(String(score));
  await administrator
    .getByRole("textbox", { name: EXAMINATIONS.results.reason, exact: true })
    .fill(reason);
  await press(administrator, EXAMINATIONS.results.correct);
  await expect(
    administrator.getByRole("list", { name: EXAMINATIONS.results.history }),
  ).toContainText(reason);
}
