/**
 * The day of a room, from its slips to a candidate who comes too late: who is
 * let in, by whom, and with which code. None of it differs with the test, so
 * SKD CPNS shows it for every testing programme that asks for it.
 */
import { type Browser, expect, type Page } from "@playwright/test";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as CANDIDATES } from "@provatia/staff-interface/strings/candidates";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as SETTINGS } from "@provatia/staff-interface/strings/settings";
import { readFileSync } from "node:fs";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import { newPage, publishExamination } from "../../steps/simulation.ts";
import {
  admit,
  type Candidate,
  closeExamination,
  createExamination,
  importCandidates,
  press,
  signInStaff,
} from "../../steps/staff.ts";
import { entriesOf } from "./delivery.ts";
import type { Runs } from "./runs.ts";

const { examinations, invigilation, moves } = EXAMINATIONS;

const TEST = "SKD CPNS";

const ROOM = "Lab 2";

/** The width of the photo that the administrator stores, in pixels. */
const PHOTO_WIDTH = 160;

/** The administrator has photos held, and stores that of `candidate`. */
async function storePhoto(
  administrator: Page,
  { name, reference }: Candidate,
): Promise<void> {
  await administrator.goto("/settings");
  await administrator
    .getByRole("link", { name: SETTINGS.photos.title })
    .click();
  await administrator
    .getByRole("textbox", { name: SETTINGS.photos.retention })
    .fill("30");
  // An earlier run on the same database may have turned them on.
  await administrator
    .getByRole("button", {
      name: new RegExp(`^(${SETTINGS.photos.turnOn}|${WORDS.save})$`),
    })
    .click();
  await expect(administrator.getByText(SETTINGS.photos.held(30))).toBeVisible();
  await administrator.goto("/candidates");
  const search = administrator.getByLabel(CANDIDATES.startsWith);
  await search.fill(reference);
  await search.press("Enter");
  // Before the search, the list may hold others of the name.
  const found = administrator.getByRole("link", { name });
  await expect(found).toHaveCount(1);
  await found.click();
  await administrator
    .locator('input[type=file][accept="image/jpeg,image/png"]')
    .setInputFiles({
      name: "mars.png",
      mimeType: "image/png",
      buffer: readFileSync(
        new URL("../../../../content/planets/images/mars.png", import.meta.url),
      ),
    });
  await press(administrator, CANDIDATES.storePhoto);
  await expect(administrator.getByText(CANDIDATES.photoHeld)).toBeVisible();
}

/** The administrator gives the candidate `name` of the examination `id` ROOM. */
async function giveRoom(
  administrator: Page,
  id: string,
  { name }: Candidate,
): Promise<void> {
  await administrator.goto(`/examinations/${id}/candidates`);
  await administrator.getByRole("link", { name, exact: true }).click();
  await administrator
    .getByRole("textbox", { name: examinations.room, exact: true })
    .fill(ROOM);
  await press(administrator, WORDS.save);
  await expect(
    administrator.getByText(examinations.contextSaved(name)),
  ).toBeVisible();
}

/**
 * The administrator assigns `member` to every room of the examination `id`,
 * `title`: once a candidate has a room, nobody else sees who waits.
 */
async function assign(
  administrator: Page,
  member: Page,
  id: string,
  title: string,
): Promise<void> {
  const words = SETTINGS.staffMembers;
  const own = (await (await member.request.get("/v1/me")).json()) as {
    readonly id: string;
  };
  await administrator.goto(`/settings/staff-members/${own.id}`);
  await administrator
    .getByRole("combobox", { name: words.examination })
    .selectOption(id);
  await press(administrator, words.assign);
  await expect(
    administrator.getByText(words.assignment(title, words.everyRoom), {
      exact: true,
    }),
  ).toBeVisible();
}

/** Expects `candidate` to have nothing to start the test with. */
async function expectNoStart(candidate: Page): Promise<void> {
  await expect(candidate.getByRole("button", { name: "Start" })).toHaveCount(0);
}

/**
 * The runs of a room: Dewi, whose photo is held, is admitted, starts with the
 * code announced in the room, is taken ill, and is moved to a make-up
 * examination; Eko is refused at the check; and Fajar comes after the close.
 */
export async function roomRuns(runs: Runs, browser: Browser): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const dewi = { name: "Dewi Lestari", reference: `${mark}-1` };
  const eko = { name: "Eko Prasetyo", reference: `${mark}-2` };
  const fajar = { name: "Fajar Nugroho", reference: `${mark}-3` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "skd-cpns",
    test: TEST,
    candidates: [dewi, eko, fajar],
    mark,
    admitsByCode: false,
    startCodeMinutes: 15,
  });
  await storePhoto(administrator, dewi);
  await giveRoom(administrator, id, dewi);
  const [coordinator, invigilator] = await signInStaff(
    administrator,
    ["coordinator", "invigilator"] as const,
    () => newPage(browser),
    mark,
  );
  for (const member of [coordinator, invigilator]) {
    await assign(administrator, member, id, `${TEST}, ${mark}`);
  }

  await runs.run("slip with photo and room", async () => {
    const slips = await administrator.context().newPage();
    await slips.goto(`/examinations/${id}/access-codes`);
    await press(slips, examinations.print);
    await slips.emulateMedia({ media: "print" });
    const slip = slips
      .locator(".staff-slips li")
      .filter({ hasText: dewi.reference });
    // The slips are hidden from assistive technology, which reads the list
    // of codes on the screen.
    await expect(slip.getByAltText(invigilation.photo)).toHaveJSProperty(
      "naturalWidth",
      PHOTO_WIDTH,
    );
    for (const text of [dewi.name, examinations.slipRoom(ROOM), codeOf(dewi)]) {
      await expect(slip.getByText(text, { exact: true })).toBeVisible();
    }
  });

  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(dewi));
  await expectPage(candidate, `Wait to be let in, ${dewi.name}.`);
  await invigilator.goto(`/examinations/${id}/invigilation`);
  await runs.run("photo beside the waiting entry", async () => {
    const waiting = invigilator
      .locator(".staff-needs")
      .getByRole("listitem")
      .filter({ hasText: dewi.reference });
    await expect(
      waiting.getByRole("img", { name: invigilation.photo }),
    ).toHaveJSProperty("naturalWidth", PHOTO_WIDTH);
  });

  await runs.run("refused at the check", async () => {
    const refused = await newPage(browser);
    await enterCode(refused, codeOf(eko));
    await expectPage(refused, `Wait to be let in, ${eko.name}.`);
    await expectNoStart(refused);
    await press(
      invigilator,
      `${invigilation.refuse} ${eko.name}, ${eko.reference}`,
    );
    await expectPage(refused, "You were not let in");
    await expectNoStart(refused);
  });

  const { release, byCoordinator, changesAt } = invigilation.startCode;
  await runs.run("coordinator apart from invigilator", async () => {
    await expect(invigilator.getByText(byCoordinator)).toBeVisible();
    await expect(
      invigilator.getByRole("button", { name: release }),
    ).toHaveCount(0);
    const refused = await invigilator.request.post(
      `/v1/examinations/${id}/start-code`,
      { headers: { Origin: new URL(invigilator.url()).origin } },
    );
    expect(refused.status()).toBe(403);
  });

  await runs.run("start code", async () => {
    await admit(invigilator, dewi);
    const code = candidate.getByRole("textbox", { name: "Start code" });
    await code.fill("K7M2QX");
    await press(candidate, "Start");
    await expect(
      candidate.getByText("The start code is not released yet."),
    ).toBeVisible();
    await coordinator.goto(`/examinations/${id}/invigilation`);
    await press(coordinator, release);
    // The invigilator announces what their own screen shows, until it changes.
    const released = invigilator.locator(".staff-start-code");
    await expect(released).toBeVisible();
    const read = await invigilator.request.get(
      `/v1/examinations/${id}/start-code`,
    );
    const { changes_at } = (await read.json()) as { changes_at: string };
    const time = await invigilator.evaluate(
      (instant) =>
        new Date(instant).toLocaleTimeString("en-GB", { timeStyle: "short" }),
      changes_at,
    );
    await expect(invigilator.getByText(changesAt(time))).toBeVisible();
    await code.fill(await released.innerText());
    await press(candidate, "Start");
    await expect(candidate.locator("provatia-item").first()).toBeVisible();
  });

  await runs.run("moved to another examination", async () => {
    const title = `${TEST}, ${mark}, make-up`;
    const group = `Make-up ${mark}`;
    await importCandidates(
      administrator,
      [{ name: "Gita Sari", reference: `${mark}-4` }],
      group,
    );
    const makeUp = await createExamination(administrator, {
      title,
      test: TEST,
      group,
    });
    const entryOfDewi = async (examination: string) =>
      (await entriesOf(administrator, examination)).find(
        ({ reference }) => reference === dewi.reference,
      );
    const entry = await entryOfDewi(id);
    await administrator.goto(
      `/examinations/${id}/invigilation/${entry?.id ?? ""}/move`,
    );
    await administrator
      .getByRole("combobox", { name: moves.to })
      .selectOption(makeUp);
    const reason = "Taken ill, 09:20";
    await administrator
      .getByRole("textbox", { name: moves.reason })
      .fill(reason);
    await press(administrator, moves.move(dewi.name));
    await expect(
      administrator.getByRole("heading", {
        name: moves.moved(dewi.name, title),
      }),
    ).toBeVisible();
    expect(entry?.attempt_count).toBe(1);
    expect((await entryOfDewi(makeUp))?.attempt_count).toBe(0);
    expect((await entryOfDewi(id))?.state).toBe("withdrawn");
    const record = await administrator.request.get(
      `/v1/examinations/${id}/entries/${entry?.id ?? ""}/record`,
    );
    expect(await record.text()).toContain(reason);
  });

  await closeExamination(administrator, id, true);
  await runs.run("no start after admission closes", async () => {
    const late = await newPage(browser);
    await enterCode(late, codeOf(fajar));
    await expectPage(late, "This examination is closed");
    await expectNoStart(late);
  });
}
