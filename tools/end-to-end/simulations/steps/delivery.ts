/**
 * The runs in a browser of the demands of delivering a real examination,
 * which several testing programmes make alike: each does what the demand
 * asks, on an examination of a reference simulation.
 */
import { type Browser, expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as CANDIDATES } from "@provatia/staff-interface/strings/candidates";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as SETTINGS } from "@provatia/staff-interface/strings/settings";
import { readFileSync } from "node:fs";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import {
  ADMINISTRATOR,
  answer,
  endPart,
  newPage,
  option,
  place,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import {
  admit,
  closeExamination,
  createExamination,
  importCandidates,
  signInStaff,
} from "../../steps/staff.ts";
import type { Runs } from "./runs.ts";

/**
 * The run "items shared with another examination": a second examination of
 * the test of `id`, a draft for the same candidates, names `id` with the
 * questions the two share, on its page and in the confirmation of its
 * publication; once those questions are listed as shared on purpose, it
 * names none.
 */
async function sharedItems(page: Page, id: string): Promise<void> {
  await page.goto(`/examinations/${id}`);
  const title =
    (await page.getByRole("heading", { level: 1 }).textContent()) ?? "";
  // `publishExamination` titles an examination "<test>, <mark>", and its
  // group of candidates "<test> <mark>".
  const afternoon = await createExamination(page, {
    title: `${title}, afternoon`,
    test: title.split(", ")[0] ?? "",
    group: title.replace(", ", " "),
    timeZone: TIME_ZONE,
  });
  const shared = page.getByRole("list", {
    name: EXAMINATIONS.examinations.sharedItems,
  });
  await expect(shared).toContainText(`${title}: `);
  await page.getByRole("button", { name: /^Publish for / }).click();
  const confirmation = page.getByRole("alertdialog");
  await expect(confirmation).toContainText(`${title}: `);
  await confirmation.getByRole("button", { name: WORDS.cancel }).click();
  // The staff interface counts the questions; their identifiers are read
  // where the item bank gives them, here from the API.
  const read = (await (
    await page.request.get(`/v1/examinations/${afternoon}`)
  ).json()) as {
    readonly shared_items: readonly { readonly qti_identifiers: string[] }[];
  };
  const identifiers = read.shared_items.flatMap(
    ({ qti_identifiers }) => qti_identifiers,
  );
  await page.goto(`/examinations/${afternoon}/settings`);
  await page
    .getByRole("textbox", { name: EXAMINATIONS.examinations.linkingItems })
    .fill(identifiers.join(" "));
  await page.getByRole("button", { name: WORDS.save, exact: true }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `${title}, afternoon`,
  );
  await expect(
    page.getByRole("button", { name: /^Publish for / }),
  ).toBeVisible();
  await expect(shared).toHaveCount(0);
}

/** The entries of the examination `id`, as its staff session `page` reads them. */
async function entriesOf(
  page: Page,
  id: string,
): Promise<
  readonly {
    readonly id: string;
    readonly name: string;
    readonly reference: string;
    readonly state: string;
    readonly attempt_count: number;
  }[]
> {
  const listed = await page.request.get(`/v1/examinations/${id}/entries`);
  return ((await listed.json()) as { data: [] }).data;
}

/** The checks of `deliveryRuns`, by the names of their runs. */
const CHECKS = {
  "report of the examination": async (page: Page, id: string) => {
    const entries = await entriesOf(page, id);
    const [entry] = entries;
    const happened = "The power failed in the room for a minute.";
    await page.goto(`/examinations/${id}/invigilation/${entry?.id ?? ""}`);
    await page
      .getByRole("textbox", { name: EXAMINATIONS.incidents.text })
      .fill(happened);
    await page
      .getByRole("button", { name: EXAMINATIONS.incidents.record })
      .click();
    await expect(
      page.getByRole("listitem").filter({ hasText: happened }),
    ).toHaveCount(1);
    await page.goto(`/examinations/${id}`);
    await page
      .getByRole("link", { name: EXAMINATIONS.report.title })
      .first()
      .click();
    const attendance = page
      .getByRole("region", { name: EXAMINATIONS.report.attendance })
      .getByRole("row");
    // One row heads the columns.
    await expect(attendance).toHaveCount(entries.length + 1);
    for (const { name } of entries) {
      await expect(attendance.filter({ hasText: name })).toHaveCount(1);
    }
    await expect(
      page.getByText(`${entry?.name ?? ""}: ${happened}`),
    ).toBeVisible();
    await expect(page.getByText(EXAMINATIONS.report.unsigned)).toBeVisible();
    await page.getByRole("button", { name: EXAMINATIONS.report.sign }).click();
    const signature = page
      .getByRole("listitem")
      .filter({ hasText: EXAMINATIONS.report.holds });
    await expect(signature).toContainText(ADMINISTRATOR);
    await page.reload();
    await expect(signature).toContainText(ADMINISTRATOR);
  },
  "items shared with another examination": sharedItems,
  "cut of the rank": async (page: Page, id: string) => {
    await page.goto(`/examinations/${id}/results`);
    await expect(
      page
        .getByText(/\brank 1 of \d+, within the cut, which holds \d+ entr/)
        .first(),
    ).toBeVisible();
    await expect(
      page.getByText(/\brank \d+ of \d+, outside the cut, which holds/).first(),
    ).toBeVisible();
  },
};

/** The name of a run of `deliveryRuns`. */
export type DeliveryRun = keyof typeof CHECKS;

/**
 * The runs on the published examination `id`, as its administrator
 * `administrator` sees it, of those named in `names`.
 */
export async function deliveryRuns(
  runs: Runs,
  administrator: Page,
  id: string,
  names: readonly DeliveryRun[],
): Promise<void> {
  for (const name of names) {
    await runs.run(name, () => CHECKS[name](administrator, id));
  }
}

/**
 * The run "cut at three times the places": an examination of the reference
 * simulation `programme`, whose test is `test` and begins with TWK of SKD,
 * has one place and the cut `label`, and five candidates, who answer 3, 2,
 * 1, 1, and no question rightly and end with `end`. The third and the
 * fourth share the third rank, at the cut, so four pass and the last does
 * not. The thresholds are left out, which would ask each candidate to
 * answer most of the test.
 */
export async function cutRun(
  runs: Runs,
  browser: Browser,
  {
    programme,
    test,
    label,
    end,
  }: {
    readonly programme: string;
    readonly test: string;
    readonly label: string;
    readonly end: (page: Page) => Promise<void>;
  },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const candidates = [3, 2, 1, 1, 0].map((count, index) => ({
    name: `Peserta ${"ABCDE"[index] ?? ""}`,
    reference: `${mark}-${String(index + 1)}`,
    count,
  }));
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates,
    mark,
    rank: {
      outcomes: ["SCORE"],
      isRead: false,
      cut: { places: 1, multiple: 3, label },
    },
  });
  for (const candidate of candidates) {
    const page = await newPage(browser);
    await enterCode(page, codeOf(candidate));
    await page.getByRole("button", { name: "Start" }).click();
    // The best option of the first question is A, of the second B.
    for (const best of "ABC".slice(0, candidate.count)) {
      await answer(page, best);
      await page.locator('[part="next"]').click();
      await expect(option(page, best)).not.toBeChecked();
    }
    await end(page);
    await expectPage(page, "Done. All your answers are saved.");
    await page.context().close();
  }
  await closeExamination(administrator, id);
  await runs.run("cut at three times the places", async () => {
    await expect(async () => {
      await administrator.goto(`/examinations/${id}/results`);
      const { rankOf, cutOf } = EXAMINATIONS.results;
      for (const [rank, isWithin, count] of [
        [1, true, 1],
        [2, true, 1],
        [3, true, 2],
        [5, false, 1],
      ] as const) {
        await expect(
          administrator.getByText(
            new RegExp(`\\b${rankOf(rank, 5)}, ${cutOf(isWithin, 4)}`),
          ),
        ).toHaveCount(count, { timeout: 2_000 });
      }
    }).toPass({ timeout: 45_000 });
  });
}

/**
 * The runs "refused at the check" and "no start after admission closes": an
 * examination of the reference simulation `programme`, whose test is `test`,
 * admits by an invigilator; a candidate enters their code and waits, the
 * invigilator refuses them, and they cannot start; once the examination is
 * closed, another, who had not entered, enters their code and cannot start.
 */
export async function admissionRuns(
  runs: Runs,
  browser: Browser,
  { programme, test }: { readonly programme: string; readonly test: string },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const dewi = { name: "Dewi Lestari", reference: `${mark}-1` };
  const eko = { name: "Eko Prasetyo", reference: `${mark}-2` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [dewi, eko],
    mark,
    admitsByCode: false,
  });
  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(dewi));
  await runs.run("refused at the check", async () => {
    await expectPage(candidate, `You are in, ${dewi.name}.`);
    await expect(candidate.getByRole("button", { name: "Start" })).toHaveCount(
      0,
    );
    await administrator.goto(`/examinations/${id}/invigilation`);
    await administrator
      .getByRole("button", {
        name: `${EXAMINATIONS.invigilation.refuse} ${dewi.name}, ${dewi.reference}`,
      })
      .click();
    await expectPage(candidate, "You were not let in");
    await expect(candidate.getByRole("button", { name: "Start" })).toHaveCount(
      0,
    );
  });
  await closeExamination(administrator, id, true);
  const late = await newPage(browser);
  await runs.run("no start after admission closes", async () => {
    await enterCode(late, codeOf(eko));
    await expect(
      late.getByRole("heading", {
        level: 1,
        name: /^This examination is (no longer open|closed)$/,
      }),
    ).toBeVisible();
    await expect(late.getByRole("button", { name: "Start" })).toHaveCount(0);
  });
}

/**
 * The run "start code": an examination of the reference simulation
 * `programme`, whose test is `test`, asks for a start code that changes
 * every 15 minutes, and is admitted by an invigilator; a candidate enters
 * their code and is admitted, and Start without the code starts nothing;
 * the administrator, who may coordinate, releases the code on the
 * invigilation screen, and the candidate types the code shown there and
 * starts.
 */
export async function startCodeRun(
  runs: Runs,
  browser: Browser,
  { programme, test }: { readonly programme: string; readonly test: string },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const dewi = { name: "Dewi Lestari", reference: `${mark}-1` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [dewi],
    mark,
    admitsByCode: false,
    startCodeMinutes: 15,
  });
  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(dewi));
  await runs.run("start code", async () => {
    await administrator.goto(`/examinations/${id}/invigilation`);
    await admit(administrator, dewi);
    const field = candidate.getByRole("textbox", { name: "Start code" });
    await field.fill("K7M2QX");
    await candidate.getByRole("button", { name: "Start" }).click();
    await expect(
      candidate.getByText("The start code is not released yet."),
    ).toBeVisible();
    await administrator
      .getByRole("button", {
        name: EXAMINATIONS.invigilation.startCode.release,
      })
      .click();
    const announced = await administrator
      .locator(".staff-start-code")
      .innerText();
    await field.fill(announced);
    await candidate.getByRole("button", { name: "Start" }).click();
    await expect(candidate.locator("provatia-item").first()).toBeVisible();
  });
}

/**
 * The runs "coordinator apart from invigilator" and "moved to another
 * examination": an examination of the reference simulation `programme`,
 * whose test is `test`, asks for a start code; its invigilator reads that a
 * coordinator releases it, is offered no release, and is refused one, and
 * reads the code once its coordinator has released it. A candidate starts
 * with the code, is taken ill, and is moved with the reason to a second
 * examination of the test, where they have a new access code and no attempt.
 */
export async function roomStaffRuns(
  runs: Runs,
  browser: Browser,
  { programme, test }: { readonly programme: string; readonly test: string },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const dewi = { name: "Dewi Lestari", reference: `${mark}-1` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [dewi],
    mark,
    startCodeMinutes: 15,
  });
  // The make-up examination has a candidate of its own before the move.
  const group = `Make-up ${mark}`;
  await importCandidates(
    administrator,
    [{ name: "Eko Prasetyo", reference: `${mark}-2` }],
    group,
  );
  const makeUp = await createExamination(administrator, {
    title: `${test}, ${mark}, make-up`,
    test,
    group,
    timeZone: TIME_ZONE,
  });
  const [coordinator, invigilator] = await signInStaff(
    administrator,
    ["coordinator", "invigilator"] as const,
    () => newPage(browser),
    mark,
  );
  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(dewi));
  await runs.run("coordinator apart from invigilator", async () => {
    await invigilator.goto(`/examinations/${id}/invigilation`);
    await expect(
      invigilator.getByText(EXAMINATIONS.invigilation.startCode.byCoordinator),
    ).toBeVisible();
    const release = { name: EXAMINATIONS.invigilation.startCode.release };
    await expect(invigilator.getByRole("button", release)).toHaveCount(0);
    const refused = await invigilator.request.post(
      `/v1/examinations/${id}/start-code`,
      { headers: { Origin: new URL(invigilator.url()).origin } },
    );
    expect(refused.status()).toBe(403);
    await coordinator.goto(`/examinations/${id}/invigilation`);
    await coordinator.getByRole("button", release).click();
    const released = coordinator.locator(".staff-start-code");
    await expect(released).toBeVisible();
    await expect(invigilator.locator(".staff-start-code")).toHaveText(
      await released.innerText(),
    );
  });
  await candidate
    .getByRole("textbox", { name: "Start code" })
    .fill(await coordinator.locator(".staff-start-code").innerText());
  await candidate.getByRole("button", { name: "Start" }).click();
  await expect(candidate.locator("provatia-item").first()).toBeVisible();
  await runs.run("moved to another examination", async () => {
    const [entry] = await entriesOf(administrator, id);
    await administrator.goto(
      `/examinations/${id}/invigilation/${entry?.id ?? ""}/move`,
    );
    await administrator
      .getByRole("combobox", { name: EXAMINATIONS.moves.to })
      .selectOption(makeUp);
    await administrator
      .getByRole("textbox", { name: EXAMINATIONS.moves.reason })
      .fill("Taken ill, 09:20");
    await administrator
      .getByRole("button", { name: EXAMINATIONS.moves.move(dewi.name) })
      .click();
    await expect(
      administrator.getByText(EXAMINATIONS.moves.moved(dewi.name)),
    ).toBeVisible();
    const moved = (await entriesOf(administrator, makeUp)).filter(
      ({ reference }) => reference === dewi.reference,
    );
    expect(moved).toHaveLength(1);
    expect(moved[0]?.attempt_count).toBe(0);
    const [left] = await entriesOf(administrator, id);
    expect(left?.state).toBe("withdrawn");
    const record = await administrator.request.get(
      `/v1/examinations/${id}/entries/${entry?.id ?? ""}/record`,
    );
    expect(await record.text()).toContain("Taken ill, 09:20");
  });
}

/** The questions that each candidate of `exposureLimitRun` opens. */
const OPENED = 10;

/**
 * The run "no question in common": an examination of the reference
 * simulation `programme`, whose test is `test`, lets at most 40 per cent of
 * its candidates see a question while others remain; two candidates each
 * open 10 questions of its second part, whose section `section` holds two
 * versions of each, and no question is in the results of both. Drawn
 * without the limit, they would differ so once in 1,024 runs.
 */
export async function exposureLimitRun(
  runs: Runs,
  browser: Browser,
  {
    programme,
    test,
    section,
  }: {
    readonly programme: string;
    readonly test: string;
    readonly section: string;
  },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const candidates = [
    { name: "Dewi Lestari", reference: `${mark}-1` },
    { name: "Eko Prasetyo", reference: `${mark}-2` },
  ];
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates,
    mark,
    exposureLimit: 40,
  });
  for (const candidate of candidates) {
    const page = await newPage(browser);
    await enterCode(page, codeOf(candidate));
    await page.getByRole("button", { name: "Start" }).click();
    const next = page.locator('provatia-navigation [part="next"]');
    const moves = [
      () => endPart(page),
      ...Array.from({ length: OPENED - 1 }, () => () => next.click()),
      () => endPart(page),
    ];
    for (const move of moves) {
      const before = (await place(page).getAttribute("aria-label")) ?? "";
      await move();
      await expect(place(page)).not.toHaveAttribute("aria-label", before);
    }
    await endTest(page);
    await expectPage(page, "Done. All your answers are saved.");
  }
  await runs.run("no question in common", async () => {
    const listed = await administrator.request.get(
      `/v1/examinations/${id}/results`,
    );
    const { data } = (await listed.json()) as {
      readonly data: readonly {
        readonly attempts: readonly { readonly attempt: string }[];
      }[];
    };
    const seen = await Promise.all(
      data.map(async ({ attempts }) => {
        const result = await administrator.request.get(
          `/v1/attempts/${attempts[0]?.attempt ?? ""}/result`,
        );
        const { items } = (await result.json()) as {
          readonly items: readonly { readonly key: string }[];
        };
        return items
          .map(({ key }) => key)
          .filter((key) => key.startsWith(`${section}-`));
      }),
    );
    expect(seen.map((keys) => keys.length)).toEqual([OPENED, OPENED]);
    expect(new Set(seen.flat()).size).toBe(2 * OPENED);
  });
}

/**
 * The run "no question before start": the page of a candidate who is on the
 * start page shows no question.
 */
export async function noQuestionBeforeStart(
  runs: Runs,
  candidate: Page,
): Promise<void> {
  await runs.run("no question before start", async () => {
    await expect(
      candidate.getByRole("button", { name: "Start" }),
    ).toBeVisible();
    await expect(candidate.locator("provatia-item")).toHaveCount(0);
    await expect(candidate.getByText(/Soal nomor/)).toHaveCount(0);
  });
}

/** The name of a run of `identityRuns`. */
export type IdentityRun =
  "photo beside the waiting entry" | "slip with photo and room";

/** A photo of 160 by 160 pixels, as a staff member chooses one. */
const PHOTO = {
  name: "mars.png",
  mimeType: "image/png",
  buffer: readFileSync(
    new URL("../../../../content/planets/images/mars.png", import.meta.url),
  ),
};

/**
 * Gives the entry of `name`, of the examination `id`, the room `room`, on
 * the examination's candidates screen.
 */
async function giveRoom(
  page: Page,
  id: string,
  name: string,
  room: string,
): Promise<void> {
  await page.goto(`/examinations/${id}/candidates`);
  await page
    .getByRole("button", { name: EXAMINATIONS.examinations.roomOf(name) })
    .click();
  await page
    .getByRole("textbox", { name: EXAMINATIONS.examinations.room, exact: true })
    .fill(room);
  await page.getByRole("button", { name: WORDS.save, exact: true }).click();
  await expect(
    page.getByText(EXAMINATIONS.examinations.roomSaved(name)),
  ).toBeVisible();
}

/**
 * The runs of `names` on a candidate's identity: an examination of the
 * reference simulation `programme`, whose test is `test`, admits by an
 * invigilator; its administrator turns photos on, stores the photo of its
 * candidate Dewi, and gives her entry the room "Lab 2"; she enters her code
 * and waits, and her photo stands beside her entry on the invigilation
 * screen, and on her slip with her room.
 */
export async function identityRuns(
  runs: Runs,
  browser: Browser,
  { programme, test }: { readonly programme: string; readonly test: string },
  names: readonly IdentityRun[],
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const dewi = { name: "Dewi Lestari", reference: `${mark}-1` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [dewi],
    mark,
    admitsByCode: false,
  });
  await administrator.goto("/settings");
  await administrator
    .getByRole("link", { name: SETTINGS.photos.title })
    .click();
  await administrator
    .getByRole("textbox", { name: SETTINGS.photos.retention })
    .fill("30");
  await administrator
    .getByRole("button", {
      name: new RegExp(`^(${SETTINGS.photos.turnOn}|${WORDS.save})$`),
    })
    .click();
  await expect(administrator.getByText(SETTINGS.photos.held(30))).toBeVisible();
  await administrator.goto("/candidates");
  const search = administrator.getByLabel(CANDIDATES.startsWith);
  await search.fill(dewi.reference);
  await search.press("Enter");
  // Each run enters a Dewi Lestari of its own reference.
  const found = administrator.getByRole("link", { name: dewi.name });
  await expect(found).toHaveCount(1);
  await found.click();
  await administrator
    .locator('input[type=file][accept="image/jpeg,image/png"]')
    .setInputFiles(PHOTO);
  await administrator
    .getByRole("button", { name: CANDIDATES.storePhoto })
    .click();
  await expect(administrator.getByText(CANDIDATES.photoHeld)).toBeVisible();
  await giveRoom(administrator, id, dewi.name, "Lab 2");
  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(dewi));
  await expectPage(candidate, `You are in, ${dewi.name}.`);
  const checks: Record<IdentityRun, () => Promise<void>> = {
    "photo beside the waiting entry": async () => {
      await administrator.goto(`/examinations/${id}/invigilation`);
      const waiting = administrator
        .locator(".staff-needs")
        .getByRole("listitem")
        .filter({ hasText: dewi.reference });
      await expect(
        waiting.getByRole("img", { name: EXAMINATIONS.invigilation.photo }),
      ).toBeVisible();
    },
    "slip with photo and room": async () => {
      await administrator.goto(`/examinations/${id}/access-codes`);
      await administrator
        .getByRole("button", { name: EXAMINATIONS.examinations.print })
        .click();
      await administrator.emulateMedia({ media: "print" });
      const slip = administrator
        .locator(".staff-slips li")
        .filter({ hasText: dewi.reference });
      // The printed slips are hidden from assistive technology, which reads
      // the list of codes on the screen.
      const photo = slip.locator("img.staff-slip-photo");
      await expect(photo).toHaveAttribute(
        "alt",
        EXAMINATIONS.invigilation.photo,
      );
      await expect
        .poll(() =>
          photo.evaluate((image: HTMLImageElement) => image.naturalWidth),
        )
        .toBe(160);
      await expect(
        slip.getByText(EXAMINATIONS.examinations.slipRoom("Lab 2")),
      ).toBeVisible();
    },
  };
  for (const name of names) {
    await runs.run(name, checks[name]);
  }
}
