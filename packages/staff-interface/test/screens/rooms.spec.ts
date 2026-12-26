import { expect, type Page } from "@playwright/test";
import type {
  AuditRecord,
  Entry,
  Me,
  ObservedEntry,
} from "@provatia/platform-client";
import { enter, start } from "@provatia/platform-testing/candidates";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { readFileSync } from "node:fs";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import { HOUR_MILLISECONDS } from "../../src/time/units.ts";
import {
  enrolledMember,
  importMarkedPackage,
  publishedExamination,
  signInAs,
  administratorTest as test,
} from "./support.ts";

/** A photo of 160 by 160 pixels. */
const PHOTO = readFileSync(
  new URL("../../../../content/planets/images/mars.png", import.meta.url),
);

/** The words the tests read. */
const WORDS = EXAMINATIONS.examinations;

/** A published examination with `count` candidates, opening at `opensAt`. */
async function examinationOf(
  count: number,
  opensAt: Date = new Date(Date.now() - 600_000),
): Promise<{
  readonly id: string;
  readonly entries: readonly Entry[];
  readonly codes: Awaited<ReturnType<typeof publishedExamination>>["codes"];
}> {
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    count,
    {
      opens_at: opensAt.toISOString(),
      closes_at: new Date(
        opensAt.getTime() + 2 * HOUR_MILLISECONDS,
      ).toISOString(),
    },
  );
  const { data } = await asStaff<{ readonly data: readonly Entry[] }>(
    "GET",
    `/v1/examinations/${id}/entries?limit=100`,
  );
  const entries = data.toSorted((one, other) =>
    (one.reference ?? "") < (other.reference ?? "") ? -1 : 1,
  );
  return { id, entries, codes };
}

/** Gives the first half of `entries` the room "Lab 2", the rest "Lab 3". */
async function inTwoRooms(id: string, entries: readonly Entry[]) {
  for (const [place, entry] of entries.entries()) {
    await asStaff("PATCH", `/v1/examinations/${id}/entries/${entry.id}`, {
      room: place < entries.length / 2 ? "Lab 2" : "Lab 3",
    });
  }
}

/** Stores a photo of each candidate of `entries` through the browser. */
async function storePhotos(
  page: Page,
  baseURL: string,
  entries: readonly Entry[],
): Promise<void> {
  for (const { candidate_record: record } of entries) {
    const stored = await page.request.put(
      `/v1/candidate-records/${record}/photo`,
      {
        headers: { "content-type": "image/png", origin: baseURL },
        data: PHOTO,
      },
    );
    expect(stored.status()).toBe(200);
  }
}

/** Shows the slips of the examination `id` as they are printed. */
async function printSlips(page: Page, id: string) {
  await page.goto(`/examinations/${id}/access-codes`);
  await page.getByRole("button", { name: WORDS.print }).click();
  await page.emulateMedia({ media: "print" });
  return page.locator(".staff-slips li");
}

/** platform/staff-interface/invigilation#Screen of one room */
test("with a room chosen, the invigilation screen lists its entries alone, and the control that admits everyone admits those who wait there", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, entries, codes } = await examinationOf(4);
  await inTwoRooms(id, entries);
  for (const code of codes) {
    await enter(baseURL ?? "", code.access_code);
  }
  await page.goto(`/examinations/${id}/invigilation`);
  const needing = page.locator(".staff-needs").getByRole("listitem");
  await expect(needing).toHaveCount(4);

  await page.getByRole("combobox", { name: words.room }).selectOption("Lab 2");
  await expect(needing).toHaveCount(2);
  await expect(needing.filter({ hasText: WORDS.inRoom("Lab 3") })).toHaveCount(
    0,
  );
  await expect(needing.first()).toContainText(WORDS.inRoom("Lab 2"));
  // A key admits at once; a pointer's press on rows that just moved is
  // left out.
  await page
    .getByRole("button", { name: words.admitEveryone(2) })
    .press("Enter");
  await expect(page.getByText(words.admittedCount(2))).toBeVisible();
  const { data } = await asStaff<{ readonly data: readonly ObservedEntry[] }>(
    "GET",
    `/v1/examinations/${id}/observation`,
  );
  expect(
    data.map(({ room, state }) => `${room ?? ""} ${state}`).toSorted(),
  ).toEqual([
    "Lab 2 admitted",
    "Lab 2 admitted",
    "Lab 3 waiting",
    "Lab 3 waiting",
  ]);
});

/** platform/staff-interface/invigilation#Whole room paused */
test("with a room chosen, a pause of the whole room suspends the attempts of that room alone", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, entries, codes } = await examinationOf(4);
  await inTwoRooms(id, entries);
  const tokens = [];
  for (const code of codes) {
    tokens.push(await enter(baseURL ?? "", code.access_code));
  }
  await asStaff("POST", `/v1/examinations/${id}/admission`);
  for (const token of tokens) {
    await start(baseURL ?? "", token);
  }
  await page.goto(`/examinations/${id}/invigilation`);
  await page.getByRole("combobox", { name: words.room }).selectOption("Lab 2");

  await page.getByRole("button", { name: words.wholeRoom }).click();
  await page.getByRole("button", { name: words.pauseEveryone(2) }).click();

  await expect(page.getByText(words.pausedCount(2))).toBeVisible();
  const { data } = await asStaff<{ readonly data: readonly ObservedEntry[] }>(
    "GET",
    `/v1/examinations/${id}/observation`,
  );
  expect(
    data
      .map(({ room, attempt }) => `${room ?? ""} ${attempt?.state ?? ""}`)
      .toSorted(),
  ).toEqual([
    "Lab 2 suspended",
    "Lab 2 suspended",
    "Lab 3 in_progress",
    "Lab 3 in_progress",
  ]);
});

/** platform/staff-interface/examinations#Session cancelled on its page */
test("everyone of a room that is not used is given another on its page, and enters with the code they have", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.rooms;
  const { id, entries, codes } = await examinationOf(4);
  await inTwoRooms(id, entries);
  await page.goto(`/examinations/${id}/rooms`);
  await page.getByRole("link", { name: "Lab 2" }).click();

  const move = page.getByRole("button", { name: words.move(2) });
  await move.click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: words.move(2) })
    .press("Enter");

  await expect(page.getByText(words.moved(2, 0, "Lab 2"))).toBeVisible();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Lab 3");
  for (const code of codes) {
    await enter(baseURL ?? "", code.access_code);
  }
  const { data } = await asStaff<{ readonly data: readonly ObservedEntry[] }>(
    "GET",
    `/v1/examinations/${id}/observation`,
  );
  expect(data.map(({ room, state }) => `${room ?? ""} ${state}`)).toEqual(
    Array(4).fill("Lab 3 waiting"),
  );
});

/** platform/entries#Room on the slip */
test("a room given on the candidates screen stands on the candidate's slip", async ({
  page,
}) => {
  const { id, entries } = await examinationOf(2);
  const [first] = entries;
  const name = first?.name ?? "";
  await page.goto(`/examinations/${id}/candidates`);
  await page.getByRole("link", { name }).click();
  await page
    .getByRole("textbox", { name: WORDS.room, exact: true })
    .fill("Lab 2");
  await page.getByRole("button", { name: ENGLISH.save, exact: true }).click();
  await expect(page.getByText(WORDS.contextSaved(name))).toBeVisible();
  await page.getByRole("link", { name: WORDS.entries }).click();
  await expect(
    page.getByRole("listitem").filter({ hasText: "Lab 2" }),
  ).toHaveCount(1);

  const slips = await printSlips(page, id);
  await expect(slips).toHaveCount(2);
  await expect(slips.filter({ hasText: name })).toContainText(
    WORDS.slipRoom("Lab 2"),
  );
});

/** services/api-conventions#Change without a tag */
test("a room is saved though the entry is read slowly, the change sent on what was read", async ({
  page,
}) => {
  const { id, entries } = await examinationOf(1);
  const [first] = entries;
  const name = first?.name ?? "";
  const entry = `/v1/examinations/${id}/entries/${first?.id ?? ""}`;
  const answer = Promise.withResolvers<undefined>();
  await page.route(`**${entry}`, async (route) => {
    if (route.request().method() === "GET") {
      await answer.promise;
    }
    await route.continue();
  });
  const room = page.getByRole("textbox", { name: WORDS.room, exact: true });
  const read = page.waitForRequest(`**${entry}`);
  await page.goto(`/examinations/${id}/candidates/${first?.id ?? ""}`);
  await read;
  // Nothing is changed that the screen has not read.
  await expect(room).toHaveCount(0);
  answer.resolve(undefined);
  await room.fill("Lab 2");
  const change = page.waitForRequest(
    (made) => made.method() === "PATCH" && made.url().endsWith(entry),
  );
  await page.getByRole("button", { name: ENGLISH.save, exact: true }).click();
  expect(await (await change).headerValue("if-match")).not.toBeNull();

  await expect(page.getByText(WORDS.contextSaved(name))).toBeVisible();
  expect(await asStaff<Entry>("GET", entry)).toMatchObject({ room: "Lab 2" });
});

/** platform/staff-interface/actions#Settings changed by two people */
test("a room saved after a colleague gave another is refused in plain words, and saved once asked again", async ({
  page,
}) => {
  const { id, entries } = await examinationOf(1);
  const [first] = entries;
  const name = first?.name ?? "";
  const entry = `/v1/examinations/${id}/entries/${first?.id ?? ""}`;
  await page.goto(`/examinations/${id}/candidates/${first?.id ?? ""}`);
  const room = page.getByRole("textbox", { name: WORDS.room, exact: true });
  await room.fill("Lab 2");
  await asStaff("PATCH", entry, { room: "Lab 3" });
  const save = page.getByRole("button", { name: ENGLISH.save, exact: true });
  await save.click();

  await expect(
    page.getByText(ENGLISH.problems.precondition_failed),
  ).toBeVisible();
  await expect(room).toHaveValue("Lab 2");
  await save.click();
  await expect(page.getByText(WORDS.contextSaved(name))).toBeVisible();
  expect(await asStaff<Entry>("GET", entry)).toMatchObject({ room: "Lab 2" });
});

/**
 * platform/staff-interface/examinations#Slips the day before
 * platform/audit#Photo returned to an administrator
 */
test("slips printed the afternoon before hold each candidate's photo, and each photo printed is recorded", async ({
  page,
  baseURL,
}) => {
  const { id, entries } = await examinationOf(
    20,
    new Date(Date.now() + 16 * HOUR_MILLISECONDS),
  );
  await storePhotos(page, baseURL ?? "", entries);

  const slips = await printSlips(page, id);
  await expect(slips).toHaveCount(20);
  const photos = page.locator(".staff-slips .staff-slip-photo");
  await expect(photos).toHaveCount(20);
  await expect
    .poll(() =>
      photos.evaluateAll((shown) =>
        shown.every((photo) => (photo as HTMLImageElement).naturalWidth > 0),
      ),
    )
    .toBe(true);
  const me = await asStaff<Me>("GET", "/v1/me");
  for (const entry of entries) {
    const { data } = await asStaff<{ readonly data: readonly AuditRecord[] }>(
      "GET",
      `/v1/audit-records?action=entry.view_photo&resource=${entry.id}`,
    );
    expect(data.map(({ actor }) => actor)).toEqual([me.id]);
  }
});

test("slips printed from the browser's own menu hold each candidate's photo", async ({
  page,
  baseURL,
}) => {
  const { id, entries } = await examinationOf(
    2,
    new Date(Date.now() + 16 * HOUR_MILLISECONDS),
  );
  await storePhotos(page, baseURL ?? "", entries);

  // No press of the page's button: the print of Ctrl+P.
  await page.goto(`/examinations/${id}/access-codes`);
  await expect(page.getByRole("button", { name: WORDS.print })).toBeVisible();
  await page.emulateMedia({ media: "print" });
  const photos = page.locator(".staff-slips .staff-slip-photo");
  await expect(photos).toHaveCount(2);
  await expect
    .poll(() =>
      photos.evaluateAll((shown) =>
        shown.every((photo) => (photo as HTMLImageElement).naturalWidth > 0),
      ),
    )
    .toBe(true);
  await expect(photos.first()).toBeVisible();
});

/** platform/staff-interface/examinations#Slips printed two days before */
test("slips printed two days before say from when the photo is printed, and hold none", async ({
  page,
  baseURL,
}) => {
  const { id, entries } = await examinationOf(
    2,
    new Date(Date.now() + 50 * HOUR_MILLISECONDS),
  );
  await storePhotos(page, baseURL ?? "", entries);

  const slips = await printSlips(page, id);
  await expect(slips).toHaveCount(2);
  for (const slip of await slips.all()) {
    await expect(slip).toContainText(/The photo is printed from .+\d[:.]\d{2}/);
  }
  await expect(page.locator(".staff-slip-photo")).toHaveCount(0);
});

/** platform/staff-interface/examinations#Slips of one room */
test("an invigilator assigned to a room prints the slips of its candidates, and the pages say that the others print theirs", async ({
  page,
  baseURL,
}) => {
  const { id, entries } = await examinationOf(4);
  await inTwoRooms(id, entries);
  const sari = await enrolledMember("invigilator");
  const words = SETTINGS.staffMembers;
  const { title } = await asStaff<{ readonly title: string }>(
    "GET",
    `/v1/examinations/${id}`,
  );
  await page.goto(`/settings/staff-members/${sari.id}`);
  await page
    .getByRole("combobox", { name: words.examination })
    .selectOption(id);
  await page.getByRole("combobox", { name: words.room }).selectOption("Lab 2");
  await page.getByRole("button", { name: words.assign }).click();
  await expect(
    page.getByText(words.assignment(title, "Lab 2"), { exact: true }),
  ).toBeVisible();

  await signInAs(page, baseURL ?? "", sari);
  const slips = await printSlips(page, id);
  await expect(slips).toHaveCount(2);
  for (const slip of await slips.all()) {
    await expect(slip).toContainText(WORDS.slipRoom("Lab 2"));
  }
  await expect(page.getByText(WORDS.otherRoomsPrinted)).toBeVisible();
});

/** platform/staff-interface/examinations#Photos that come slowly */
test("a print waits as long as photos come, and says how many slips lack one before it prints them without it", async ({
  page,
  baseURL,
}) => {
  const { id, entries } = await examinationOf(3);
  await storePhotos(page, baseURL ?? "", entries);
  const come = entries.map(() => Promise.withResolvers<undefined>());
  for (const [place, entry] of entries.entries()) {
    await page.route(`**/entries/${entry.id}/photo`, async (route) => {
      await come[place]?.promise;
      await route.continue();
    });
  }
  await page.addInitScript(() => {
    window.print = () => {
      document.body.dataset["printed"] = "";
    };
  });
  await page.clock.install();
  await printSlips(page, id);

  const photos = page.locator(".staff-slips .staff-slip-photo");
  for (const count of [1, 2]) {
    await page.clock.runFor(6_000);
    come[count - 1]?.resolve(undefined);
    await expect
      .poll(() =>
        photos.evaluateAll(
          (shown) =>
            shown.filter(
              (photo) => (photo as HTMLImageElement).naturalWidth > 0,
            ).length,
        ),
      )
      .toBe(count);
  }
  const printed = page.locator("body[data-printed]");
  const asking = page.getByRole("alertdialog");
  await expect(asking).toHaveCount(0);
  await page.clock.runFor(10_000);
  await expect(asking).toContainText(WORDS.slipsWithoutPhoto(1));
  await expect(printed).toHaveCount(0);

  await asking.getByRole("button", { name: WORDS.printAnyway }).press("Enter");
  await expect(printed).toBeAttached();
  await expect(asking).toHaveCount(0);
  await expect(photos).toHaveCount(2);
});

/** platform/staff-interface/examinations#QR code that does not load */
test("slips whose QR code did not load for want of a connection are printed with it once it is loaded again", async ({
  page,
}) => {
  const { id } = await examinationOf(3);
  const drawing = "**/assets/qr-code-*.js";
  await page.route(drawing, (route) => route.abort());
  await page.addInitScript(() => {
    window.print = () => {
      document.body.dataset["printed"] = "";
    };
  });
  await printSlips(page, id);
  const asking = page.getByRole("alertdialog");
  await expect(asking).toContainText(WORDS.slipsWithoutQrCode(3));
  const printed = page.locator("body[data-printed]");
  await expect(printed).toHaveCount(0);

  await page.unroute(drawing);
  await asking.getByRole("button", { name: ENGLISH.retry }).press("Enter");
  await expect(printed).toBeAttached();
  await expect(page.locator(".staff-slips img")).toHaveCount(3);
});
