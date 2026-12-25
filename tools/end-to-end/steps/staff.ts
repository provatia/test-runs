/**
 * The parts of the staff members in an examination, each done on the
 * screens of the staff interface, in English.
 */
import { expect, type Locator, type Page } from "@playwright/test";
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import { enrollmentCode } from "@provatia/platform-testing/authenticator";
import {
  type Enrolled,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";
import { clockTime, signIn } from "@provatia/platform-testing/staff-screens";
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

/** Presses the button `name` of `page`. */
async function press(page: Page, name: string): Promise<void> {
  await page.getByRole("button", { name, exact: true }).press("Enter");
}

/** Expects `page` to say `text` of what was done. */
async function expectSaid(page: Page, text: string): Promise<void> {
  await expect(page.locator(".staff-toast")).toContainText(text);
}

/** Confirms the action `name` in the dialog `page` asks about it in. */
async function confirm(page: Page, name: string): Promise<void> {
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name, exact: true })
    .press("Enter");
}

/** Imports `file` on the screen at `path`. */
async function importFile(
  page: Page,
  path: string,
  file: { name: string; mimeType: string; buffer: Buffer },
): Promise<void> {
  await page.goto(path);
  await page.locator("input[type=file]").setInputFiles(file);
  await press(page, WORDS.files.import);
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
 * The staff member `emailAddress` opens their invitation `link`, sets a
 * password, and enrols in two-step verification.
 */
export async function acceptInvitation(
  page: Page,
  link: string,
  emailAddress: string,
): Promise<Enrolled> {
  await page.goto(link);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const key = (await page.locator(".staff-key code").textContent()) ?? "";
  const { code, step } = enrollmentCode(key);
  await page.locator("input[name=code]").fill(code);
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(
    WORDS.signInLink.readyHeading,
  );
  return { emailAddress, key, step };
}

/** An invitation to the staff, as its screen or the operator gives it. */
export interface Invitation {
  readonly link: string;
  readonly emailAddress: string;
}

/** Accepts an invitation on `page`, and signs in with what it set up. */
export async function joinStaff(
  page: Page,
  { link, emailAddress }: Invitation,
): Promise<void> {
  const enrolled = await acceptInvitation(page, link, emailAddress);
  await signIn(page, enrolled, enrolled.step);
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
  const invitations: Invitation[] = [];
  for (const [place, role] of roles.entries()) {
    const emailAddress = `${role}.${String(place)}.${mark}@example.org`;
    const name = `${ROLES[role]} ${String(place)}`;
    const link = await inviteStaffMember(administrator, {
      name,
      emailAddress,
      role,
    });
    invitations.push({ link, emailAddress });
  }
  return (await Promise.all(
    invitations.map(async (invitation) => {
      const page = await open();
      await joinStaff(page, invitation);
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
  await importFile(author, "/item-bank/import", {
    name: "package.zip",
    mimeType: "application/zip",
    buffer: Buffer.from(packageArchive(directory)),
  });
  // The screen says that a large package takes some minutes, and the
  // reference simulations import side by side.
  await expect(
    author.getByRole("listitem").filter({ hasText: title }),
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
    await picker
      .getByRole("button", { name: `${assembly.add} ${item}` })
      .click();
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

/**
 * The invigilator imports `candidates` in the group `group`, from a file
 * of comma-separated values.
 */
export async function importCandidates(
  invigilator: Page,
  candidates: readonly Candidate[],
  group: string,
): Promise<void> {
  const rows = candidates.map(
    ({ name, reference }) => `${reference},${name},${group}`,
  );
  await importFile(invigilator, "/candidates/import", {
    name: "candidates.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(["reference,name,groups", ...rows, ""].join("\n")),
  });
  await expect(
    invigilator.getByText(CANDIDATES.imported.created(candidates.length)),
  ).toBeVisible();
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
 * Has the sentence on `page` open the examination from 10 minutes ago for 2
 * hours by a clock in `timeZone`, with the keyboard.
 */
export async function openNow(page: Page, timeZone: string): Promise<void> {
  const opens = clockTime(new Date(Date.now() - 10 * 60_000), timeZone);
  const two = (part: number) => String(part).padStart(2, "0");
  await blankOf(page, "day").press("Enter");
  await page
    .getByLabel(EXAMINATIONS.examinations.anotherDay)
    .fill([opens.year, two(opens.month), two(opens.day)].join("-"));
  await page.keyboard.press("Escape");
  await blankOf(page, "time").press("Enter");
  await page
    .getByLabel(EXAMINATIONS.examinations.anotherTime)
    .fill(`${two(opens.hour)}:${two(opens.minute)}`);
  await page.keyboard.press("Escape");
  await blankOf(page, "length").press("Enter");
  await press(page, "2 hours");
}

/**
 * The invigilator completes the sentence that gives the test `test` to the
 * group `group`, open from 10 minutes ago for 2 hours by a clock in
 * `timeZone`, with `markers` markers of each essay, two within a tolerance
 * of 1 to the higher mark; returns the identifier of the examination, `title`.
 */
export async function createExamination(
  invigilator: Page,
  {
    title,
    test,
    group,
    timeZone,
    isAutomatic = false,
    endWaits = false,
    warningMinutes,
    offersSupports = false,
    finalWhenChosen = false,
    exposureLimit,
    startCodeMinutes,
    checksMicrophone = false,
    breakMinutes,
    markers = 2,
  }: {
    readonly title: string;
    readonly test: string;
    readonly group: string;
    readonly timeZone: string;
    /** Whether an entry is admitted as its code is entered. */
    readonly isAutomatic?: boolean;
    /** Whether a candidate's end waits until every question is answered. */
    readonly endWaits?: boolean;
    /** The minutes left when a candidate is warned, where not 5. */
    readonly warningMinutes?: number;
    /** Whether every candidate may turn on contrast, larger text, and notes. */
    readonly offersSupports?: boolean;
    /** Whether the first option a candidate confirms is their final answer. */
    readonly finalWhenChosen?: boolean;
    /** The share of the candidates, in per cent, that may see a question. */
    readonly exposureLimit?: number;
    /** The minutes the start code changes after, where it has one. */
    readonly startCodeMinutes?: number;
    /** Whether candidates check their sound and microphone before Start. */
    readonly checksMicrophone?: boolean;
    /** The minutes the breaks of a candidate may take, where limited. */
    readonly breakMinutes?: number;
    /** How many people mark each response. */
    readonly markers?: 1 | 2;
  },
): Promise<string> {
  await invigilator.goto("/examinations/new");
  await blankOf(invigilator, "test").click();
  const search = invigilator.getByRole("searchbox", {
    name: EXAMINATIONS.examinations.findTest,
  });
  await search.fill(test);
  // Enter asks for the list at once, and a click waits until it is there. The
  // list before takes no press from then on, one already on its way included.
  await search.press("Enter");
  await invigilator.getByRole("button", { name: test, exact: true }).click();
  await blankOf(invigilator, "takers").click();
  await press(invigilator, group);
  await openNow(invigilator, timeZone);

  await invigilator
    .locator("summary", { hasText: EXAMINATIONS.examinations.moreSettings })
    .click();
  await invigilator
    .getByRole("textbox", { name: EXAMINATIONS.examinations.title })
    .fill(title);
  if (isAutomatic) {
    await invigilator
      .getByRole("radio", {
        name: EXAMINATIONS.examinations.admissions.automatic,
      })
      // The control hides the input it draws a circle for.
      .check({ force: true });
  }
  if (startCodeMinutes !== undefined) {
    await invigilator
      .getByRole("textbox", {
        name: EXAMINATIONS.examinations.startCodeMinutes,
      })
      .fill(String(startCodeMinutes));
  }
  if (breakMinutes !== undefined) {
    await invigilator
      .getByRole("textbox", { name: EXAMINATIONS.examinations.breakMinutes })
      .fill(String(breakMinutes));
  }
  if (checksMicrophone) {
    await invigilator
      .getByRole("radio", {
        name: EXAMINATIONS.examinations.deviceChecks.sound_and_microphone,
      })
      // The control hides the input it draws a circle for.
      .check({ force: true });
  }
  if (warningMinutes !== undefined) {
    await invigilator
      .getByRole("textbox", { name: EXAMINATIONS.examinations.warningMinutes })
      .fill(String(warningMinutes));
  }
  if (exposureLimit !== undefined) {
    await invigilator
      .getByRole("textbox", {
        name: EXAMINATIONS.examinations.exposureLimit,
      })
      .fill(String(exposureLimit));
  }
  if (finalWhenChosen) {
    await invigilator
      .getByRole("checkbox", {
        name: EXAMINATIONS.examinations.finalWhenChosen,
      })
      // The control hides the input it draws a box for.
      .check({ force: true });
  }
  if (offersSupports) {
    await invigilator
      .locator("summary", { hasText: NEEDS.more(0) })
      .press("Enter");
    for (const support of [
      NEEDS.supports["high-contrast"].label,
      NEEDS.supports["text-appearance"].label,
      NEEDS.supports["note-taking-on-screen"].label,
    ]) {
      await invigilator
        .getByRole("checkbox", { name: support })
        // The control hides the input it draws a box for.
        .check({ force: true });
    }
  }
  if (endWaits) {
    await invigilator
      .getByRole("checkbox", {
        name: EXAMINATIONS.examinations.endWaits,
      })
      // The control hides the input it draws a box for.
      .check({ force: true });
  }
  if (markers === 2) {
    await invigilator
      .getByRole("radio", {
        name: EXAMINATIONS.examinations.twoMarkers,
        exact: true,
      })
      // The control hides the input it draws a circle for.
      .check({ force: true });
    await invigilator
      .getByRole("textbox", { name: EXAMINATIONS.examinations.tolerance })
      .fill("1");
    await invigilator
      .getByRole("combobox", { name: EXAMINATIONS.examinations.resolution })
      .selectOption({ label: EXAMINATIONS.examinations.resolutions.higher });
  }
  await press(invigilator, EXAMINATIONS.examinations.submitCreate);
  await expect(invigilator.getByRole("heading", { level: 1 })).toHaveText(
    title,
  );
  return new URL(invigilator.url()).pathname.split("/").at(-1) ?? "";
}

/**
 * Gives, on the settings of the draft `examination`, its candidates their
 * results as each attempt ends where `atCompletion`; with
 * `solutions`, their answers and the solutions, from the close or as their
 * result is released; where `mayCancel`, the choice to cancel a result;
 * with `rank`, a rank by its outcomes, which candidates see where
 * `isRead`; where `scoreBoard`, a score board; and, where `scoreReports`,
 * a score report of each final result.
 */
export async function chooseResults(
  manager: Page,
  examination: string,
  {
    atCompletion,
    solutions,
    mayCancel = false,
    rank,
    scoreBoard = false,
    scoreReports = false,
  }: {
    readonly atCompletion: boolean;
    readonly solutions?: "at_close" | "at_completion";
    readonly mayCancel?: boolean;
    readonly rank?: {
      readonly outcomes: readonly string[];
      readonly isRead: boolean;
      readonly cut?: {
        readonly places: number;
        readonly multiple: number;
        readonly label: string;
        readonly eligible?: string;
      };
    };
    readonly scoreBoard?: boolean;
    readonly scoreReports?: boolean;
  },
): Promise<void> {
  await manager.goto(`/examinations/${examination}/settings`);
  if (atCompletion) {
    await manager
      .getByRole("radio", {
        name: EXAMINATIONS.examinations.releasedWhen.at_completion,
      })
      // The control hides the input it draws a circle for.
      .check({ force: true });
  }
  if (solutions !== undefined) {
    await manager
      .getByRole("combobox", { name: EXAMINATIONS.examinations.candidatesRead })
      .selectOption({
        label: EXAMINATIONS.examinations.reads.score_responses_and_solutions,
      });
    await manager
      .getByRole("radio", {
        name:
          solutions === "at_close"
            ? EXAMINATIONS.examinations.solutionsWhen.at_close
            : EXAMINATIONS.examinations.solutionsWhen.at_completion,
      })
      .check({ force: true });
  }
  if (mayCancel) {
    await manager
      .getByRole("checkbox", { name: EXAMINATIONS.examinations.mayCancel })
      .check();
  }
  for (const outcome of rank?.outcomes ?? []) {
    await manager
      .getByRole("combobox", { name: EXAMINATIONS.examinations.rankOutcome })
      .selectOption(outcome);
    await press(manager, EXAMINATIONS.examinations.addToRank);
  }
  if (rank?.isRead === true) {
    await manager
      .getByRole("checkbox", {
        name: EXAMINATIONS.examinations.rankShown,
      })
      .check();
  }
  if (rank?.cut !== undefined) {
    const { places, multiple, label, eligible } = rank.cut;
    await manager
      .getByRole("checkbox", {
        name: EXAMINATIONS.examinations.cut,
      })
      .check();
    await manager
      .getByRole("textbox", { name: EXAMINATIONS.examinations.cutPlaces })
      .fill(String(places));
    await manager
      .getByRole("textbox", { name: EXAMINATIONS.examinations.cutMultiple })
      .fill(String(multiple));
    await manager
      .getByRole("textbox", { name: EXAMINATIONS.examinations.cutLabel })
      .fill(label);
    if (eligible !== undefined) {
      await manager
        .getByRole("combobox", {
          name: EXAMINATIONS.examinations.cutEligible,
        })
        .selectOption(eligible);
    }
  }
  if (scoreBoard) {
    await manager
      .getByRole("checkbox", { name: EXAMINATIONS.examinations.boardShown })
      .check();
  }
  if (scoreReports) {
    await manager
      .getByRole("checkbox", {
        name: EXAMINATIONS.examinations.reportsIssued,
      })
      .check();
  }
  await press(manager, WORDS.save);
  await expectSaid(manager, WORDS.saved);
}

/**
 * Gives the entry of `candidate`, in the examination `examination`, the
 * values `chosen`, identifiers or where `type` says so a number, as the
 * context variable `variable`, on the screen of its candidates.
 */
export async function chooseFor(
  manager: Page,
  examination: string,
  candidate: Candidate,
  [variable, chosen]: readonly [string, readonly string[]],
  type: "identifiers" | "float" = "identifiers",
): Promise<void> {
  await manager.goto(`/examinations/${examination}/candidates`);
  await press(
    manager,
    EXAMINATIONS.examinations.entryContextOf(candidate.name),
  );
  await press(manager, WORDS.context.addVariable);
  await manager
    .getByRole("textbox", { name: WORDS.context.variableName })
    .fill(variable);
  await manager
    .getByRole("combobox", { name: WORDS.context.variableType })
    .selectOption(type);
  await manager
    .getByRole("textbox", { name: WORDS.context.variableValue })
    .fill(chosen.join(" "));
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
    codes.set(
      (await row.locator(".provatia-row-note").textContent()) ?? "",
      (await row.locator("code").textContent()) ?? "",
    );
  }
  return codes;
}

/** The invigilator admits `candidate`, who waits. */
export async function admit(
  invigilator: Page,
  { name, reference }: Candidate,
): Promise<void> {
  await press(
    invigilator,
    `${EXAMINATIONS.invigilation.admit} ${name}, ${reference}`,
  );
  await expect(invigilator.getByRole("heading", { level: 1 })).toHaveText(
    EXAMINATIONS.invigilation.allIsWell,
  );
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
  await expect(invigilator.getByRole("heading", { level: 1 })).toHaveText(
    EXAMINATIONS.invigilation.allIsWell,
  );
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
      .filter({ hasText: EXAMINATIONS.incidents.breaks.suspended }),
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
  const breaks = administrator
    .getByRole("listitem")
    .filter({ hasText: EXAMINATIONS.report.happened("break.taken", name, "") });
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
 * response of each of `questions` the mark `mark`, with two keys; each mark
 * returns to that list.
 */
export async function markListed(
  marker: Page,
  questions: readonly string[],
  mark: number,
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
    await marker.keyboard.press(String(mark));
    await marker.keyboard.press("Enter");
    await expectSaid(marker, EXAMINATIONS.marking.recorded(String(mark)));
  }
  await marker.waitForURL(/\/marking$/);
}

/**
 * The marker gives the one response of each of the `questions` of the
 * examination `title`, named as its list of questions names them, the mark
 * `mark`, with two keys; each mark returns to that list.
 */
export async function markEachQuestion(
  marker: Page,
  title: string,
  questions: readonly string[],
  mark: number,
): Promise<void> {
  await awaitResponses(marker, title, questions.length);
  await marker
    .getByRole("button", {
      name: EXAMINATIONS.examinations.ofExamination(
        EXAMINATIONS.examinations.mark,
        title,
      ),
    })
    .click();
  await markListed(marker, questions, mark);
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
    ).toBeVisible();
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
  for (const name of names) {
    await administrator
      .getByRole("checkbox", { name: EXAMINATIONS.results.choose(name) })
      // The control hides the input it draws a box for.
      .check({ force: true });
  }
  await release(administrator, names.length);
}

/** A cohort score as the API writes it. */
export interface CohortScore {
  readonly method: "standardised" | "irt_2pl";
  readonly target: string;
  readonly source?: string;
  readonly discrimination?: string;
  readonly difficulty?: string;
  readonly items_of?: string;
  readonly mean: number;
  readonly standard_deviation: number;
}

/**
 * Has `manager` state the cohort scores `scores` of the draft
 * `examination`, from the link of its results settings to their screen.
 */
export async function stateCohortScores(
  manager: Page,
  examination: string,
  scores: readonly CohortScore[],
): Promise<void> {
  await manager.goto(`/examinations/${examination}/settings`);
  await manager
    .getByRole("link", { name: EXAMINATIONS.examinations.changeCohortScores })
    .click();
  const { cohort } = EXAMINATIONS.results;
  for (const [index, score] of scores.entries()) {
    await press(manager, cohort.add);
    const group = manager.getByRole("group", {
      name: cohort.scoreNumber(index + 1),
      exact: true,
    });
    const fill = (label: string, value: string | number | undefined) =>
      value === undefined
        ? Promise.resolve()
        : group.getByRole("textbox", { name: label }).fill(String(value));
    if (score.method === "irt_2pl") {
      await group
        .getByRole("radio", { name: cohort.irt_2pl })
        // The control hides the input it draws a circle for.
        .check({ force: true });
    }
    await fill(cohort.target, score.target);
    await fill(cohort.source, score.source);
    await fill(cohort.discrimination, score.discrimination);
    await fill(cohort.difficulty, score.difficulty);
    await fill(cohort.itemsOf, score.items_of);
    await fill(cohort.mean, score.mean);
    await fill(cohort.deviation, score.standard_deviation);
  }
  await press(manager, cohort.save);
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
    administrator.getByRole("table", {
      name: EXAMINATIONS.results.correctionsOf(ESSAY),
    }),
  ).toContainText(reason);
}
