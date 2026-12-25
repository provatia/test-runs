/**
 * What a staff member meets on a screen while something else happens: a
 * colleague changes the same thing, the connection is slow or lost, or they
 * leave the screen half-way and return.
 */
import { expect, type Page } from "@playwright/test";
import type {
  DisclosedAccessCode,
  Examination,
  ExaminationInFull,
  InvitedStaffMember,
  ListedContent,
  ObservedEntry,
  ResultsOfEntry,
  StaffMember,
  Test,
} from "@provatia/platform-client";
import { codeAfter } from "@provatia/platform-testing/authenticator";
import { enter, ESSAY, start } from "@provatia/platform-testing/candidates";
import { reach } from "@provatia/platform-testing/screen-check";
import {
  enrolledAdministrator,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";
import { signIn } from "@provatia/platform-testing/staff-screens";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH as CANDIDATES } from "../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import {
  test as anyoneTest,
  DISPLAY_NAME,
  enrolledMember,
  importMarkedPackage,
  markedDraft,
  markEssay,
  type PageOf,
  publishedExamination,
  registerMarked,
  signInAs,
  sitExamination,
  administratorTest as test,
  toastOf,
  uniqueEmailAddress,
  uniqueMark,
  untilCompleted,
} from "./support.ts";

/** The heading of the screen `page` shows. */
function headingOf(page: Page) {
  return page.getByRole("heading", { level: 1 });
}

/**
 * An examination in which each of `count` candidates is admitted and has
 * ended, with the essay of the first `essays` of them to mark.
 */
async function writtenExamination(
  publicUrl: string,
  count: number,
  essays: number,
): Promise<Awaited<ReturnType<typeof publishedExamination>>> {
  const examination = await publishedExamination(
    await importMarkedPackage(),
    count,
  );
  for (const [index, code] of examination.codes.entries()) {
    await sitExamination(
      publicUrl,
      examination.id,
      code,
      index < essays ? ESSAY : {},
    );
  }
  await untilCompleted(examination.id, count);
  return examination;
}

/** The entries of `examination`, as an invigilator observes them. */
async function observed(
  examination: string,
): Promise<readonly ObservedEntry[]> {
  const { data } = await asStaff<PageOf<ObservedEntry>>(
    "GET",
    `/v1/examinations/${examination}/observation`,
  );
  return data;
}

test.describe("a colleague acts meanwhile", () => {
  /** platform/staff-interface#Examination closed while its close is asked about */
  test("a question that is open stays the one that was asked when the examination is closed", async ({
    page,
  }) => {
    const words = EXAMINATIONS.examinations;
    const { id, title } = await publishedExamination(
      await importMarkedPackage(),
      1,
    );
    const made: string[] = [];
    page.on("request", (request) => {
      if (request.method() !== "GET") {
        made.push(`${request.method()} ${new URL(request.url()).pathname}`);
      }
    });
    await page.goto(`/examinations/${id}`);
    await page.getByRole("button", { name: ENGLISH.more }).click();
    await page.getByRole("button", { name: words.close }).click();
    const dialog = page.getByRole("alertdialog");
    await expect(dialog).toHaveAccessibleName(words.closeTitle(title));

    await asStaff("POST", `/v1/examinations/${id}/close`);
    // An examination's screen reads it again every 10 seconds (stage.ts).
    await expect(page.locator(".staff-lead")).toContainText(words.stages.done, {
      timeout: 15_000,
    });

    await expect(dialog).toHaveAccessibleName(words.closeTitle(title));
    await dialog.getByRole("button", { name: words.close }).press("Enter");
    await expect(dialog).toHaveCount(0);
    expect(made).toEqual([`POST /v1/examinations/${id}/close`]);
  });

  /** platform/staff-interface#Examination published and closed by a colleague */
  test("the list follows an examination that is published and closed", async ({
    page,
  }) => {
    const words = EXAMINATIONS.examinations;
    const mark = await importMarkedPackage();
    const [record] = await registerMarked(mark, 2);
    const { id, title } = await markedDraft(mark);
    const path = `/v1/examinations/${id}`;
    await asStaff("POST", `${path}/entries`, {
      candidate_records: [record?.id],
    });
    await page.goto("/examinations");
    const row = (list: string) =>
      page
        .getByRole("list", { name: list, exact: true })
        .getByRole("listitem")
        .filter({ hasText: title });
    await expect(row(words.next)).toBeVisible();

    // Within the 15 seconds of "What needs someone now stands first".
    await asStaff("POST", `${path}/publication`);
    await expect(row(words.now)).toBeVisible({ timeout: 15_000 });
    await expect(row(words.next)).toHaveCount(0);

    await asStaff("POST", `${path}/close`);
    await expect(row(words.done)).toBeVisible({ timeout: 15_000 });
    // It is never shown as done and as open at once.
    expect(await row(words.now).count()).toBe(0);
  });

  /** platform/staff-interface#Candidate who comes as everyone is admitted */
  test("the button that admits everyone admits those the invigilator sees, and nobody who came since", async ({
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
    const seen = await observed(id);
    await page.route(/\/observation(\?|$)/, (route) =>
      route.fulfill({ json: { data: seen } }),
    );
    await page.goto(`/examinations/${id}/invigilation`);
    const admit = page.getByRole("button", { name: words.admitEveryone(2) });
    await expect(admit).toBeVisible();
    await enter(baseURL ?? "", late?.access_code ?? "");
    await admit.press("Enter");
    await expect(toastOf(page)).toContainText(words.admittedCount(2));

    const states = new Map(
      (await observed(id)).map(({ id: entry, state }) => [entry, state]),
    );
    expect(codes.map(({ entry }) => states.get(entry))).toEqual([
      "admitted",
      "admitted",
      "waiting",
    ]);
  });

  /** platform/staff-interface#Refused once let in */
  test("a refusal of a candidate admitted meanwhile says that they wait no more, and nothing of their code", async ({
    page,
    baseURL,
  }) => {
    const words = EXAMINATIONS.invigilation;
    const { id, codes } = await publishedExamination(
      await importMarkedPackage(),
      1,
    );
    const [code] = codes;
    await enter(baseURL ?? "", code?.access_code ?? "");
    await page.goto(`/examinations/${id}/invigilation/${code?.entry ?? ""}`);
    const refuse = page.getByRole("button", {
      name: words.refuse,
      exact: true,
    });
    await expect(refuse).toBeVisible();
    // The screen learns nothing more until the press.
    await page.route(/\/v1\//, async (route) => {
      if (route.request().method() !== "GET") {
        await route.continue();
      }
    });
    await asStaff(
      "POST",
      `/v1/examinations/${id}/entries/${code?.entry ?? ""}/admission`,
    );
    await refuse.click();
    await expect(page.getByRole("alert")).toHaveText(
      "They are not waiting any more.",
    );
  });

  /** platform/staff-interface#Result that becomes final while the release is asked about */
  test("a release releases the results its button counts, and none that became final since", async ({
    page,
    baseURL,
  }) => {
    const words = EXAMINATIONS.results;
    const { id } = await writtenExamination(baseURL ?? "", 2, 1);
    const path = `/v1/examinations/${id}`;
    await asStaff("POST", `${path}/close`);
    await page.goto(`/examinations/${id}/results`);
    await page.getByRole("button", { name: words.release(1) }).click();
    await markEssay(id);
    await page
      .getByRole("alertdialog")
      .getByRole("button", { name: words.release(1) })
      .press("Enter");
    await expect(toastOf(page)).toContainText(words.releasedNow(1));
    const { data } = await asStaff<PageOf<ResultsOfEntry>>(
      "GET",
      `${path}/results`,
    );
    expect(
      data.filter((entry) => entry.released_at !== undefined),
    ).toHaveLength(1);
  });

  /** platform/staff-interface#Settings changed by two people */
  test("settings saved after a colleague's change are refused, shown with the colleague's, and keep what each changed once saved again", async ({
    page,
  }) => {
    const words = EXAMINATIONS.examinations;
    const mark = await importMarkedPackage();
    const { id, title } = await markedDraft(mark);
    const path = `/v1/examinations/${id}`;
    await page.goto(`/examinations/${id}`);
    const settings = page
      .getByRole("main")
      .getByRole("link", { name: words.settings, exact: true });
    await settings.click();
    await page
      .getByRole("combobox", { name: words.candidatesRead })
      .selectOption("nothing");
    await page
      .getByRole("main")
      .getByRole("link", { name: title, exact: true })
      .click();
    await asStaff("PATCH", path, { title: `Mars, renamed, ${mark}` });

    await settings.click();
    const reads = page.getByRole("combobox", { name: words.candidatesRead });
    await expect(reads).toHaveValue("nothing");
    const save = page.getByRole("button", { name: ENGLISH.save, exact: true });
    await save.click();
    await expect(page.getByRole("main")).toContainText(
      ENGLISH.problems.precondition_failed,
    );
    await expect(
      page.getByRole("textbox", { name: words.title, exact: true }),
    ).toHaveValue(`Mars, renamed, ${mark}`);
    await expect(reads).toHaveValue("nothing");
    await save.click();
    await expect(toastOf(page)).toContainText(ENGLISH.saved);
    expect(await asStaff<Examination>("GET", path)).toMatchObject({
      title: `Mars, renamed, ${mark}`,
      candidates_read: "nothing",
    });
  });

  /** platform/staff-interface#Test changed by two authors */
  test("of two authors who change a test at the same time, the later is told of the other's version", async ({
    page,
  }) => {
    const words = ITEM_BANK.assembly;
    const mark = await importMarkedPackage();
    const { data: items } = await asStaff<PageOf<ListedContent>>(
      "GET",
      `/v1/content?kind=item&title=${mark}`,
    );
    const assembly = {
      title: `Mars, assembled, ${mark}`,
      navigation_mode: "nonlinear",
      parts: [
        {
          title: "Mars",
          sections: [{ title: "Moons", items: [{ item: items[0]?.id }] }],
        },
      ],
    };
    const { id } = await asStaff<Test>("POST", "/v1/tests", assembly);
    await page.goto(`/item-bank/${id}/revision`);
    const save = page.getByRole("button", { name: words.submitRevision(2) });
    await expect(save).toBeVisible();
    await asStaff("POST", `/v1/tests/${id}/versions`, assembly);
    await save.click();
    await expect(toastOf(page)).toContainText(words.savedAfter(3));
    await expect(page).toHaveURL(`/item-bank/${id}/versions/3`);
  });

  /** platform/staff-interface#Role taken away meanwhile */
  test("a name saved after a colleague took a role away is refused, shown without the role, and saved again without giving it back", async ({
    page,
  }) => {
    const words = SETTINGS.staffMembers;
    const name = `Citra Lestari ${uniqueMark()}`;
    const { staff_member: member } = await asStaff<InvitedStaffMember>(
      "POST",
      "/v1/staff-members",
      {
        display_name: name,
        email_address: uniqueEmailAddress(),
        roles: ["administrator", "marker"],
      },
    );
    await page.goto(`/settings/staff-members/${member.id}`);
    await page.getByRole("textbox", { name: words.name }).fill(`${name} Dewi`);
    await asStaff("PATCH", `/v1/staff-members/${member.id}`, {
      roles: ["marker"],
    });
    const save = page.getByRole("button", { name: ENGLISH.save, exact: true });
    await save.click();
    await expect(page.getByRole("main")).toContainText(
      ENGLISH.problems.precondition_failed,
    );
    await expect(
      page.getByRole("checkbox", {
        name: ENGLISH.roleNames.administrator,
      }),
    ).not.toBeChecked();
    await expect(page.getByRole("textbox", { name: words.name })).toHaveValue(
      `${name} Dewi`,
    );
    await save.click();
    await expect(toastOf(page)).toContainText(ENGLISH.saved);
    expect(
      await asStaff<StaffMember>("GET", `/v1/staff-members/${member.id}`),
    ).toMatchObject({ display_name: `${name} Dewi`, roles: ["marker"] });
  });

  test("a staff member who left is not changed by an administrator who has not seen what another did to them, and reads it", async ({
    page,
  }) => {
    const words = SETTINGS.staffMembers;
    const { staff_member: member } = await asStaff<InvitedStaffMember>(
      "POST",
      "/v1/staff-members",
      {
        display_name: `Citra Lestari ${uniqueMark()}`,
        email_address: uniqueEmailAddress(),
        roles: ["marker"],
      },
    );
    const path = `/v1/staff-members/${member.id}`;
    const main = page.getByRole("main");
    const open = async () => {
      await asStaff("POST", `${path}/deactivation`);
      await page.goto(`/settings/staff-members/${member.id}`);
      await expect(main).toContainText(words.signInDeactivated);
    };

    await open();
    await asStaff("POST", `${path}/activation`);
    await page.getByRole("button", { name: words.removeName }).click();
    await page
      .getByRole("alertdialog")
      .getByRole("button", { name: words.removeName })
      .press("Enter");
    await expect(main).toContainText(words.rules.staff_member_active);
    // The words of the API, which are English in either language.
    await expect(main.locator('p[lang="en"]')).toHaveCount(0);
    expect(await asStaff<StaffMember>("GET", path)).toMatchObject({
      display_name: member.display_name,
      active: true,
    });

    await open();
    await asStaff("DELETE", `${path}/name`);
    await page.getByRole("button", { name: words.activate }).click();
    await expect(main).toContainText(words.rules.former_staff_member);
  });

  /** platform/staff-interface#One suspended before everyone */
  test("a pause of the whole room is not taken back for one who was paused before it", async ({
    page,
    baseURL,
  }) => {
    const words = EXAMINATIONS.invigilation;
    const { id, codes } = await publishedExamination(
      await importMarkedPackage(),
      3,
    );
    const path = `/v1/examinations/${id}`;
    const tokens = [];
    for (const code of codes) {
      tokens.push(await enter(baseURL ?? "", code.access_code));
    }
    await asStaff("POST", `${path}/admission`);
    for (const token of tokens) {
      await start(baseURL ?? "", token);
    }
    await asStaff(
      "POST",
      `${path}/entries/${codes[0]?.entry ?? ""}/suspension`,
    );
    await page.goto(`/examinations/${id}/invigilation`);
    await page.getByRole("button", { name: words.wholeRoom }).click();
    await page.getByRole("button", { name: words.pauseEveryone(2) }).click();
    await expect(toastOf(page)).toContainText(words.pausedCount(2));
    // No operation of the API resumes these two and not the third.
    await expect(
      toastOf(page).getByRole("button", { name: ENGLISH.undo }),
    ).toHaveCount(0);
  });
});

test.describe("the connection is slow or lost meanwhile", () => {
  /** platform/staff-interface#Candidates added in quick succession */
  test("candidates added one after another are all entered, however slow the answers are", async ({
    page,
  }) => {
    const words = EXAMINATIONS.examinations;
    const mark = await importMarkedPackage();
    const records = await registerMarked(mark, 3);
    const { id } = await markedDraft(mark);
    await page.goto(`/examinations/${id}/candidates`);
    await page.getByRole("searchbox", { name: words.findOrAdd }).fill(mark);
    const answer = Promise.withResolvers<undefined>();
    await page.route(`**/v1/examinations/${id}/entries`, async (route) => {
      if (route.request().method() === "POST") {
        await answer.promise;
      }
      await route.continue();
    });
    for (const { name } of records) {
      await page
        .getByRole("button", { name: CANDIDATES.addMember(name) })
        .click();
    }
    answer.resolve(undefined);
    await expect(page.getByRole("main")).toContainText(words.enteredCount(3));
  });

  /** platform/staff-interface#Answer that comes late */
  test("an answer that comes once the staff member has gone elsewhere leaves them there", async ({
    page,
  }) => {
    const words = CANDIDATES;
    const name = `Year 12 ${uniqueMark()}`;
    const answer = Promise.withResolvers<undefined>();
    await page.route("**/v1/groups", async (route) => {
      if (route.request().method() === "POST") {
        await answer.promise;
      }
      await route.continue();
    });
    await page.goto("/candidates/groups");
    await page.getByRole("textbox", { name: words.groupName }).fill(name);
    const created = page.waitForResponse(
      (response) => response.request().method() === "POST",
    );
    await page.getByRole("button", { name: words.createGroup }).click();
    await page
      .getByRole("main")
      .getByRole("link", { name: ENGLISH.areas.candidates })
      .click();
    await expect(headingOf(page)).toHaveText(ENGLISH.areas.candidates);
    answer.resolve(undefined);
    await (await created).finished();
    // The interface has been given the answer by the second frame after it.
    await page.evaluate(
      () =>
        new Promise((resolve) => {
          requestAnimationFrame(() => {
            requestAnimationFrame(resolve);
          });
        }),
    );
    expect(new URL(page.url()).pathname).toBe("/candidates");
    await page.getByRole("link", { name: words.groups }).click();
    await expect(page.getByRole("link", { name })).toBeVisible();
  });

  /** platform/staff-interface#Connection lost after a mark */
  test("a mark that is recorded as the connection is lost is said to be recorded, and nothing is said of what is left", async ({
    page,
    baseURL,
  }) => {
    const words = EXAMINATIONS.marking;
    const { id } = await writtenExamination(baseURL ?? "", 2, 2);
    await expect
      .poll(
        async () =>
          (await asStaff<ExaminationInFull>("GET", `/v1/examinations/${id}`))
            .responses_to_mark,
      )
      .toBe(2);
    await page.goto(`/examinations/${id}/marking`);
    await page
      .getByRole("button", {
        name: words.ofItem(words.takes.mark, words.question(3)),
      })
      .click();
    await expect(headingOf(page)).toHaveText(words.question(3));
    await expect(page.getByText(words.left(2))).toBeVisible();
    await page.keyboard.press("4");
    await page.route("**/next-response", (route) => route.abort());
    await page.keyboard.press("Enter");
    await expect(toastOf(page)).toContainText(words.recorded("4"));
    await expect(headingOf(page)).toHaveText(words.title);
    await expect(toastOf(page)).not.toContainText(
      ENGLISH.problems.no_response_to_mark,
    );
  });

  test("the buttons of a candidate at their desk come once the connection is back", async ({
    page,
    baseURL,
  }) => {
    const words = EXAMINATIONS.invigilation;
    const { id, codes } = await publishedExamination(
      await importMarkedPackage(),
      1,
    );
    const [code] = codes;
    await enter(baseURL ?? "", code?.access_code ?? "");
    await page.route(`**/v1/examinations/${id}`, (route) => route.abort());
    await page.goto(`/examinations/${id}/invigilation/${code?.entry ?? ""}`);
    const retry = page.getByRole("button", { name: ENGLISH.retry });
    await expect(retry).toBeVisible();
    await page.unrouteAll();
    await retry.click();
    const admit = page.getByRole("button", { name: words.admit, exact: true });
    await admit.press("Enter");
    await expect(toastOf(page)).toContainText(
      words.admittedOne(code?.name ?? ""),
    );
    // The button pressed goes, and the focus is not lost with it.
    await expect(admit).toHaveCount(0);
    await expect(headingOf(page)).toBeFocused();
  });

  test("the room says that it may have changed while it cannot be read, and goes on by itself", async ({
    page,
  }) => {
    const words = EXAMINATIONS.invigilation;
    const { id } = await publishedExamination(await importMarkedPackage(), 1);
    await page.goto(`/examinations/${id}/invigilation`);
    await expect(headingOf(page)).toHaveText(words.allIsWell);
    await page.route("**/v1/**", (route) => route.abort());
    const behind = page.getByRole("alert").filter({ hasText: words.isBehind });
    await expect(behind).toBeVisible();
    await page.unrouteAll();
    await expect(behind).toHaveCount(0);
  });

  /** platform/staff-interface#Connection lost while signing in again */
  anyoneTest(
    "a sign-in again whose answer is lost keeps what was entered, and is tried again",
    async ({ page }) => {
      const enrolled = await enrolledAdministrator(
        uniqueEmailAddress(),
        DISPLAY_NAME,
      );
      const step = await signIn(page, enrolled, enrolled.step);
      await page.goto("/candidates/new");
      const name = page.getByRole("textbox", { name: CANDIDATES.name });
      await name.fill("Eka Putri");
      await page.evaluate(() => fetch("/v1/sign-out", { method: "POST" }));
      await page
        .getByRole("button", { name: CANDIDATES.submit, exact: true })
        .press("Enter");
      await page.locator("input[type=password]").fill(PASSWORD);
      await page.keyboard.press("Enter");
      const field = page.getByRole("textbox", { name: ENGLISH.signIn.code });
      const { code } = await codeAfter(enrolled.key, step);

      // Neither the sign-in nor, after it, who signed in is answered.
      await page.route("**/v1/sign-in", (route) => route.abort());
      await field.fill(code);
      await expect(page.getByRole("alert").last()).toContainText(
        ENGLISH.unavailable,
      );
      await expect(field).toHaveValue("");
      await page.unrouteAll();
      await page.route("**/v1/me", (route) => route.abort());
      await field.fill(code);
      const retry = page.getByRole("button", { name: ENGLISH.retry });
      await expect(retry).toBeVisible();
      await page.unrouteAll();
      await retry.click();
      await expect(name).toHaveValue("Eka Putri");
    },
  );
});

/** platform/staff-interface#Candidate withdrawn by mistake */
test("a candidate withdrawn by mistake is entered again by the press that takes it back, with the code they have", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  const name = codes[0]?.name ?? "";
  await page.goto(`/examinations/${id}/candidates`);
  const row = page
    .getByRole("list", { name: words.entries })
    .getByRole("listitem");
  await page
    .getByRole("button", { name: words.withdrawCandidate(name) })
    .click();
  await expect(toastOf(page)).toContainText(words.withdrawn(name));
  await toastOf(page).getByRole("button", { name: ENGLISH.undo }).click();
  await expect(toastOf(page)).toContainText(words.reinstated(name));
  await expect(row).toContainText(words.entryStates.absent);
  const { data: disclosed } = await asStaff<{
    readonly data: readonly DisclosedAccessCode[];
  }>("GET", `/v1/examinations/${id}/access-codes`);
  expect(disclosed).toHaveLength(1);
  expect(disclosed[0]?.access_code).toBe(codes[0]?.access_code);
});

/** platform/staff-interface#Candidate taken off a draft by mistake */
test("a candidate taken off a draft by mistake is entered again by the press that takes it back", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  const records = await registerMarked(mark, 2);
  const { id } = await markedDraft(mark);
  await asStaff("POST", `/v1/examinations/${id}/entries`, {
    candidate_records: records.map((record) => record.id),
  });
  await page.goto(`/examinations/${id}/candidates`);
  const { name = "" } = records[0] ?? {};
  const rows = page
    .getByRole("list", { name: words.entries })
    .getByRole("listitem");
  await page.getByRole("button", { name: words.removeCandidate(name) }).click();
  await expect(toastOf(page)).toContainText(words.removed(name));
  await expect(rows).toHaveCount(1);
  await expect(rows).not.toContainText(name);
  await toastOf(page).getByRole("button", { name: ENGLISH.undo }).click();
  await expect(rows).toHaveCount(2);
  await expect(rows.filter({ hasText: name })).toHaveCount(1);
});

test("a long list stays where it is as a candidate far down is withdrawn", async ({
  page,
}) => {
  const words = EXAMINATIONS.examinations;
  const { id, candidates } = await publishedExamination(
    await importMarkedPackage(),
    20,
  );
  const { name = "", reference = "" } = candidates.at(-1) ?? {};
  await page.goto(`/examinations/${id}/candidates`);
  const row = page.getByRole("listitem").filter({ hasText: reference });
  await page
    .getByRole("button", { name: words.withdrawCandidate(name), exact: true })
    .press("Enter");
  await expect(row).toContainText(words.entryStates.withdrawn);
  // The way back, after the button that opens what its items read.
  await expect(row.getByRole("button").last()).toBeFocused();
  await expect(row).toBeInViewport();
});

test.describe("the screen is left half-way", () => {
  /** platform/staff-interface#Comment half written */
  test("a comment, a note of what happened, and the reason of a correction are there on return, and gone once they are sent", async ({
    page,
    baseURL,
  }) => {
    test.setTimeout(180_000);
    const { id, codes } = await writtenExamination(baseURL ?? "", 2, 2);
    const scored = await markEssay(id);
    const { data } = await asStaff<PageOf<ResultsOfEntry>>(
      "GET",
      `/v1/examinations/${id}/results`,
    );
    const attempts = data.flatMap((entry) => entry.attempts);
    const results = await Promise.all(
      attempts.map(({ attempt }) =>
        asStaff<{ readonly items: readonly { readonly response?: string }[] }>(
          "GET",
          `/v1/attempts/${attempt}/result`,
        ).then(({ items }) => ({
          attempt,
          isScored: items.some(({ response }) => response === scored),
        })),
      ),
    );
    const attempt = results.find(({ isScored }) => isScored)?.attempt ?? "";
    const { marking, incidents, results: resultWords } = EXAMINATIONS;

    await page.goto(`/examinations/${id}/marking`);
    await page
      .getByRole("button", {
        name: marking.ofItem(marking.takes.mark, marking.question(3)),
      })
      .click();
    await expect(headingOf(page)).toHaveText(marking.question(3));
    await page.keyboard.press("4");
    await page.locator("summary", { hasText: marking.comment }).click();
    const comment = page.getByRole("textbox", { name: marking.comment });
    await comment.fill("Names the oxide, and");
    await page.goBack();
    await expect(headingOf(page)).toHaveText(marking.title);
    await page.goForward();
    await expect(comment).toHaveValue("Names the oxide, and");
    await page.getByRole("button", { name: marking.recordMark("4") }).click();
    await expect(toastOf(page)).toContainText(marking.recorded("4"));
    // Nothing is left to mark, so the list of the questions comes back.
    await expect(headingOf(page)).toHaveText(marking.title);

    /** Leaves the screen of `address` with `text` in the field and returns. */
    const leave = async (address: string, label: string, text: string) => {
      await page.evaluate((path) => {
        window.history.pushState(null, "", path);
        window.dispatchEvent(new PopStateEvent("popstate"));
      }, address);
      const field = page.getByRole("textbox", { name: label, exact: true });
      await field.fill(text);
      await page.getByRole("main").getByRole("link").first().click();
      await expect(field).toHaveCount(0);
      await page.goBack();
      await expect(field).toHaveValue(text);
      return field;
    };
    const note = await leave(
      `/examinations/${id}/invigilation/${codes[0]?.entry ?? ""}`,
      incidents.text,
      "A telephone rings",
    );
    await page.getByRole("button", { name: incidents.record }).click();
    await expect(toastOf(page)).toContainText(incidents.recorded);
    await expect(note).toHaveValue("");

    await leave(
      `/examinations/${id}/results/${attempt}/${scored}`,
      resultWords.reason,
      "Appeal upheld",
    );
  });

  /** platform/staff-interface#Signing out with something half entered */
  test("an examination half made is there on return, until it is thrown away, and signing out asks first", async ({
    page,
  }) => {
    const { account } = ENGLISH;
    const { examinations: words } = EXAMINATIONS;
    const areas = page.getByRole("navigation", {
      name: ENGLISH.shell.navigation,
    });
    const create = page.getByRole("link", { name: words.create });
    await page.goto("/examinations");
    await create.click();
    await page.getByRole("button", { name: words.whom }).click();
    await page.getByRole("button", { name: words.later }).click();
    await page
      .getByRole("banner")
      .getByRole("link", { name: DISPLAY_NAME })
      .click();
    await page.getByRole("button", { name: account.signOut }).click();
    const dialog = page.getByRole("alertdialog");
    await expect(dialog).toHaveAccessibleName(account.signOutTitle);
    await reach(page, dialog.getByRole("button", { name: ENGLISH.cancel }));
    await page.keyboard.press("Enter");

    await areas.getByRole("link", { name: ENGLISH.areas.examinations }).click();
    await create.click();
    const taker = page.getByRole("button", { name: words.laterChosen });
    await expect(taker).toBeVisible();
    await page.getByRole("button", { name: ENGLISH.startOver }).click();
    await expect(headingOf(page)).toBeFocused();
    await expect(taker).toHaveCount(0);
    await expect(page.getByText(ENGLISH.restored)).toHaveCount(0);
  });

  /** platform/staff-interface#Signing out with something half entered */
  test("signing out with an examination half made is carried out once it is confirmed", async ({
    page,
    baseURL,
  }) => {
    const { account } = ENGLISH;
    const { examinations: words } = EXAMINATIONS;
    await signInAs(page, baseURL ?? "", await enrolledMember("invigilator"));
    await page.goto("/examinations");
    await page.getByRole("link", { name: words.create }).click();
    await page.getByRole("button", { name: words.whom }).click();
    await page.getByRole("button", { name: words.later }).click();
    await page
      .getByRole("banner")
      .getByRole("link", { name: DISPLAY_NAME })
      .click();
    await page.getByRole("button", { name: account.signOut }).click();
    await page
      .getByRole("alertdialog")
      .getByRole("button", { name: account.signOut })
      .press("Enter");

    await expect(headingOf(page)).toHaveText(ENGLISH.signIn.title);
  });

  test("what is removed from a test is not offered back on another screen, where nothing would bring it back", async ({
    page,
  }) => {
    const words = ITEM_BANK.assembly;
    const mark = await importMarkedPackage();
    await page.goto("/item-bank/assembly");
    await page
      .getByRole("searchbox", { name: ENGLISH.content.titleContains })
      .fill(mark);
    await page.getByRole("button", { name: words.addShown(4) }).click();
    await page
      .getByRole("button", { name: words.removeItem(`${mark} Larger moon`) })
      .click();
    const undo = toastOf(page).getByRole("button", { name: ENGLISH.undo });
    await expect(undo).toBeVisible();
    await page
      .getByRole("main")
      .getByRole("link", { name: ENGLISH.areas.itemBank })
      .click();
    await expect(headingOf(page)).toHaveText(ENGLISH.areas.itemBank);
    await expect(undo).toHaveCount(0);
  });

  /** platform/staff-interface#Refusal after a removal */
  test("what was removed is offered back no longer once the test is refused, whose reason is seen whole on a narrow screen", async ({
    page,
  }) => {
    const { assembly: words } = ITEM_BANK;
    const mark = await importMarkedPackage();
    await page.setViewportSize({ width: 320, height: 640 });
    await page.goto("/item-bank/assembly");
    await page
      .getByRole("searchbox", { name: ENGLISH.content.titleContains })
      .fill(mark);
    await page.getByRole("button", { name: words.addShown(4) }).press("Enter");
    await page
      .getByRole("button", { name: words.removeItem(`${mark} Larger moon`) })
      .press("Enter");
    const said = toastOf(page).getByText(words.removed(`${mark} Larger moon`));
    await expect(said).toBeVisible();
    await page.getByRole("button", { name: words.submitNew }).press("Enter");
    const reason = page.getByText(words.rules.settings["/title"]);
    await expect(reason).toBeInViewport({ ratio: 1 });
    // Sooner than it goes by itself.
    await expect(said).toHaveCount(0, { timeout: 2000 });
    const isSeen = await reason.evaluate((element) => {
      const { left, right, top, bottom } = element.getBoundingClientRect();
      const [x, y] = [(left + right) / 2, (top + bottom) / 2];
      return element.contains(document.elementFromPoint(x, y));
    });
    expect(isSeen).toBe(true);
  });
});
