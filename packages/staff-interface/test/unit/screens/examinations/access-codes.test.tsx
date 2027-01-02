import "../../../../src/screens/examinations/examinations.css";

import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { Button } from "../../../../src/components/index.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { INDONESIAN } from "../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../src/locales/localization.tsx";
import { qrCodeImage } from "../../../../src/qr-code.ts";
import { AccessCodeScreen } from "../../../../src/screens/examinations/access-codes.tsx";
import { Slips } from "../../../../src/screens/examinations/slips.tsx";
import { readWorkbook } from "../../../../src/spreadsheets/workbook.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  cellsOf,
  press,
  savedFiles,
  settle,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, roomWith } from "./support.ts";

vi.mock(import("../../../../src/qr-code.ts"), { spy: true });

const WORDS = EXAMINATIONS.examinations;
const STRINGS = { en: ENGLISH, id: INDONESIAN };

/** The link the platform gives, whose host is not that of the test's page. */
const LINK = "https://platform.example/candidate/#AAAABBBBCCCC";

const BUDI: DisclosedAccessCode = {
  entry: "ent_1",
  entry_number: 73_104,
  room: null,
  name: "Budi Santoso",
  reference: "2027-0042",
  access_code: "AAAABBBBCCCC",
  entry_url: LINK,
  attempt_open: false,
};

/**
 * The screen of the codes of a published examination in `language`: that of
 * Budi alone, with what else `code` gives it, `settings` the examination, and
 * `reach` the invigilator who looks at it. `answer` answers any other request.
 */
function showCodes(
  code: Partial<DisclosedAccessCode> = {},
  settings: Partial<ExaminationInFull> = {},
  reach: Partial<Me> = {},
  language: "en" | "id" = "en",
  answer: (path: string, body?: string) => unknown = () => undefined,
): HTMLElement {
  const examination: ExaminationInFull = {
    ...DRAFT,
    state: "published",
    entries: 1,
    ...settings,
  };
  answerRequests(
    (path, body) =>
      answer(path, body) ??
      (path.includes("/access-codes")
        ? { data: [{ ...BUDI, ...code }] }
        : examination),
  );
  const me: Pick<Me, "assignments" | "photos_held" | "roles" | "scopes"> = {
    assignments: [],
    photos_held: false,
    roles: ["invigilator"],
    scopes: ["entries:write"],
    ...reach,
  };
  return showScreen(
    <LocaleContext value={{ language, strings: STRINGS[language] }}>
      <Toasts>
        <AccessCodeScreen id={examination.id} me={me as Me} />
      </Toasts>
    </LocaleContext>,
  ).host;
}

afterEach(() => {
  vi.restoreAllMocks();
});

/** platform/staff-interface/examinations#Link handed to a buyer */
test("the link copied beside a code is the one of the slip's QR code", async () => {
  const written = vi
    .spyOn(navigator.clipboard, "writeText")
    .mockResolvedValue(undefined);
  const host = showCodes();
  await expect
    .poll(() => host.querySelector(".staff-slips img")?.getAttribute("src"))
    .toBe(qrCodeImage(LINK));

  press(buttonOf(host, WORDS.copyLinkOf("Budi Santoso")));

  await expect
    .poll(() => document.body.textContent)
    .toContain(WORDS.linkCopied("Budi Santoso"));
  expect(written).toHaveBeenCalledExactlyOnceWith(LINK);
});

/** platform/staff-interface/candidates#Codes to be sent one by one */
test.for([
  [["Bandung 1"], true],
  [["Bandung 1", null], false],
] as const)(
  "whoever is given the rooms %j of an examination is told that others print the rest: %s",
  async ([rooms, isTold]) => {
    const host = showCodes(
      { room: "Bandung 1" },
      { covers_every_entry: !isTold },
      {
        assignments: rooms.map((room) => ({ examination: DRAFT.id, room })),
      },
    );
    await expect
      .poll(() => host.querySelector(".staff-slips img"))
      .not.toBeNull();
    expect(host.textContent.includes(WORDS.otherRoomsPrinted)).toBe(isTold);
  },
);

test("the codes are saved as a workbook, each with whose it is", async () => {
  const saved = vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:codes");
  const groups = ["Olimpiade", "XI IPA 2"];
  const code = { reference: "0042", room: "Lab 1", groups };
  const host = showCodes(code, {}, {}, "id");
  await expect.poll(() => host.textContent).toContain("Budi Santoso");

  press(buttonOf(host, "Unduh"));

  await expect.poll(() => saved.mock.calls.length).toBe(1);
  const workbook = await readWorkbook(saved.mock.calls[0]?.[0] as Blob);
  expect(workbook.rows.map(({ cells }) => cells)).toEqual([
    ["Nomor", "Nama", "Ruang", "Grup", "Nomor ujian", "Kode akses", "Tautan"],
    [
      "0042",
      "Budi Santoso",
      "Lab 1",
      "Olimpiade;XI IPA 2",
      "73104",
      "AAAA BBBB CCCC",
      LINK,
    ],
  ]);
});

/** Shows the codes of candidates who are in the groups `each` states by their names. */
function showGroups(
  each: Readonly<Record<string, readonly string[]>>,
): HTMLElement {
  const codes = Object.entries(each).map(([name, groups], index) => ({
    ...BUDI,
    entry: `ent_${String(index)}`,
    reference: String(index),
    name,
    groups,
  }));
  answerRequests((path) =>
    path.includes("/access-codes")
      ? { data: codes }
      : { ...DRAFT, state: "published" },
  );
  const me = { assignments: [], roles: [], scopes: [] };
  return showScreen(
    <Toasts>
      <AccessCodeScreen id={DRAFT.id} me={me as unknown as Me} />
    </Toasts>,
  ).host;
}

/** platform/staff-interface/examinations#Slips of one class */
test("the codes of one group are listed, printed, and saved alone", async () => {
  const saved = savedFiles();
  const host = showGroups({
    Budi: ["XI IPA 2"],
    Citra: ["XI IPA 1"],
    Dimas: ["XI IPA 1"],
  });
  const slips = () =>
    [...host.querySelectorAll(".staff-slips li")].map(
      ({ textContent }) => textContent,
    );
  await expect.poll(slips).toHaveLength(3);
  const choice = host.querySelector("select");
  expect([...(choice?.options ?? [])].map(({ text }) => text)).toEqual([
    WORDS.everyGroup,
    "XI IPA 1",
    "XI IPA 2",
  ]);

  await userEvent.selectOptions(choice ?? host, "XI IPA 1");

  await expect.poll(slips).toHaveLength(2);
  for (const slip of slips()) {
    expect(slip).toContain(WORDS.slipGroups("XI IPA 1"));
  }
  expect(host.textContent).not.toContain("Budi");
  buttonOf(host, WORDS.printSlips(2));
  press(buttonOf(host, WORDS.saveAccessCodes));
  await expect.poll(() => saved).toHaveLength(1);
  const [file] = saved;
  expect(file?.name).toBe(
    `${WORDS.accessCodesFile} ${DRAFT.title} XI IPA 1.xlsx`,
  );
  const [, ...rows] = await cellsOf(file);
  expect(rows.map(([, name]) => name)).toEqual(["Citra", "Dimas"]);
});

/** platform/staff-interface/examinations#Slips of those in no class */
test("the codes of those in no group are listed, printed, and saved alone", async () => {
  const saved = savedFiles();
  const host = showGroups({ Dimas: [], Citra: ["XI IPA 1"], Eka: [] });
  await expect.poll(() => host.querySelector("select")).not.toBeNull();
  const choice = host.querySelector("select");
  expect([...(choice?.options ?? [])].map(({ text }) => text)).toEqual([
    WORDS.everyGroup,
    "XI IPA 1",
    WORDS.inNoGroup,
  ]);

  await userEvent.selectOptions(choice ?? host, WORDS.inNoGroup);

  await expect
    .poll(() => host.querySelectorAll(".staff-slips li"))
    .toHaveLength(2);
  press(buttonOf(host, WORDS.saveAccessCodes));
  expect(host.textContent).not.toContain("Citra");
  await expect.poll(() => saved).toHaveLength(1);
  const [file] = saved;
  expect(file?.name).toBe(
    `${WORDS.accessCodesFile} ${DRAFT.title} ${WORDS.inNoGroup}.xlsx`,
  );
  const [, ...rows] = await cellsOf(file);
  expect(rows.map(([, name]) => name)).toEqual(["Dimas", "Eka"]);
});

test("an examination whose candidates are in no group offers no choice of one", async () => {
  const host = showGroups({ Citra: [], Dimas: [] });
  await expect.poll(() => host.textContent).toContain("Citra");
  expect(host.querySelector("select")).toBeNull();
});

/** platform/staff-interface/examinations#Examination of one class */
test("an examination of one group offers no choice of a group", async () => {
  const host = showGroups({ Citra: ["XI IPA 1"], Dimas: ["XI IPA 1"] });
  await expect.poll(() => host.textContent).toContain("Citra");
  expect(host.querySelector("select")).toBeNull();
});

test("a link the browser does not copy is said to be in the file", async () => {
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(
    new DOMException("refused", "NotAllowedError"),
  );
  const host = showCodes();
  await expect.poll(() => host.textContent).toContain("Budi Santoso");

  press(buttonOf(host, WORDS.copyLinkOf("Budi Santoso")));

  await expect
    .poll(() => document.body.textContent)
    .toContain(WORDS.linkNotCopied);
});

/** platform/staff-interface/examinations#Session moved to the afternoon */
test.each([
  { room: "Bandung 1", slips: 1 },
  { room: "Bandung 2", slips: 0 },
])(
  "an address that names $room prints $slips slips of a candidate in Bandung 1",
  async ({ room, slips }) => {
    window.history.replaceState(
      null,
      "",
      `?${new URLSearchParams({ room }).toString()}`,
    );
    onTestFinished(() => window.history.replaceState(null, "", "/"));
    const host = showCodes({ room: "Bandung 1" });
    await expect.poll(() => host.textContent).toContain(WORDS.slipRoom(room));
    expect(host.querySelectorAll(".staff-slips img")).toHaveLength(slips);
  },
);

/** An examination open now, whose slips hold photos for {@link ADMITTING}. */
const OPEN = {
  opens_at: new Date(Date.now() - 60_000).toISOString(),
  closes_at: new Date(Date.now() + 3_600_000).toISOString(),
};

/** An invigilator of an organisation that holds photos. */
const ADMITTING: Partial<Me> = {
  photos_held: true,
  scopes: ["admission:write", "entries:write"],
};

/** platform/staff-interface/accessibility#Candidates numbered from 1 */
test("the slips stand by the candidates' numbers, by their value", async () => {
  answerRequests((path) =>
    path.includes("/access-codes")
      ? {
          data: ["10", "100", "9"].map((reference) => ({
            ...BUDI,
            entry: `ent_${reference}`,
            reference,
          })),
        }
      : { ...DRAFT, state: "published" },
  );
  const me = { assignments: [], roles: [], scopes: [] };
  const { host } = showScreen(
    <Toasts>
      <AccessCodeScreen id={DRAFT.id} me={me as unknown as Me} />
    </Toasts>,
  );
  await expect
    .poll(() =>
      [...host.querySelectorAll(".staff-slips strong + span")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual(["9", "10", "100"]);
});

/** The addresses of the photos the page has asked for, each as often. */
function photosAsked(): readonly string[] {
  return performance
    .getEntriesByType("resource")
    .map(({ name }) => new URL(name).pathname)
    .filter((path) => path.endsWith("/photo"));
}

/** platform/staff-interface/examinations#Code looked up on the day */
test("a photo is read once the slips are printed, and not as the codes are shown", async () => {
  vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  vi.spyOn(window, "print").mockReturnValue();
  performance.clearResourceTimings();
  const host = showCodes({ has_photo: true }, OPEN, ADMITTING);
  await expect
    .poll(() => host.querySelectorAll(".staff-slips img"))
    .toHaveLength(2);
  press(buttonOf(host, WORDS.copyLinkOf("Budi Santoso")));
  await expect
    .poll(() => document.body.textContent)
    .toContain(WORDS.linkCopied("Budi Santoso"));
  expect(photosAsked()).toEqual([]);

  press(buttonOf(host, WORDS.print));
  await expect.poll(photosAsked).toHaveLength(1);
});

/** platform/staff-interface/examinations#Slips after the close */
test("a slip of a closed examination says nothing of a photo", async () => {
  const slipOf = async (state: "closed" | "published") => {
    const opens = { opens_at: "2099-01-06T00:00:00Z", state };
    const host = showCodes({ has_photo: true }, opens, ADMITTING);
    await expect
      .poll(() => host.querySelector(".staff-slips li"))
      .not.toBeNull();
    return host.querySelector(".staff-slips")?.textContent;
  };
  const [note = ""] = WORDS.photoPrintedFrom("|").split("|");
  expect(await slipOf("published")).toContain(note);
  expect(await slipOf("closed")).not.toContain(note);
});

/** The slips of `codes`, with the photos of `path`, and the button of a print. */
function Printed({
  codes,
  photo,
}: {
  readonly codes: readonly DisclosedAccessCode[];
  readonly photo: Parameters<typeof Slips>[0]["photo"];
}): ReactNode {
  const [isPrinting, setPrinting] = useState(false);
  return (
    <>
      <Button onPress={() => setPrinting(true)}>{WORDS.print}</Button>
      <Slips
        codes={codes}
        title="UTBK"
        hoursIn={() => DRAFT}
        photo={photo}
        othersElsewhere={undefined}
        isPrinting={isPrinting}
        setPrinting={setPrinting}
      />
    </>
  );
}

/** The code of the entry `entry`, whose record holds a photo as `isHeld` says. */
function codeOf(entry: string, isHeld: boolean): DisclosedAccessCode {
  return { ...BUDI, entry, has_photo: isHeld };
}

/** platform/staff-interface/examinations#Slips printed two days before */
test("a slip printed early says when the photo is printed, unless there is none", () => {
  const { host } = showScreen(
    <Printed
      codes={[BUDI, codeOf("ent_2", true), codeOf("ent_3", false)]}
      photo={{ is: "later", note: "From 07:00." }}
    />,
  );
  expect(
    [...host.querySelectorAll(".staff-slips > li")].map(({ textContent }) =>
      textContent.includes("From 07:00."),
    ),
  ).toEqual([true, true, false]);
});

/** A photo that loads. */
const PHOTO = document.createElement("canvas").toDataURL();

/**
 * Has each print noted with the slips as it finds them: which of them have a
 * photo and which a QR code, each drawn, and whether a dialog is open.
 */
function notedPrints(): readonly unknown[] {
  const prints: unknown[] = [];
  vi.spyOn(window, "print").mockImplementation(() => {
    const drawn = (slip: Element, picture: string) => {
      const image = slip.querySelector<HTMLImageElement>(picture);
      return image?.complete === true && image.naturalWidth > 0;
    };
    prints.push({
      slips: [...document.querySelectorAll(".staff-slips li")].map((slip) => [
        drawn(slip, ".staff-slip-photo"),
        drawn(slip, "img:not(.staff-slip-photo)"),
      ]),
      isAsking: document.querySelector("dialog") !== null,
    });
  });
  return prints;
}

/** The dialog that says what the slips lack. */
function dialog(): HTMLElement | null {
  return document.querySelector("dialog");
}

/** platform/staff-interface/examinations#Photo loaded again before the print */
test("a print says how many slips lack their photo, and has those alone loaded again", async () => {
  const prints = notedPrints();
  // The server of the tests has no photo.
  const photos = new Map([["ent_1", PHOTO]]);
  const path = vi.fn(
    (entry: string) => photos.get(entry) ?? `/none/${entry}/photo`,
  );
  performance.clearResourceTimings();
  const { host } = showScreen(
    <Printed
      codes={[
        codeOf("ent_1", true),
        codeOf("ent_2", true),
        codeOf("ent_3", false),
      ]}
      photo={{ is: "printed", path }}
    />,
  );
  press(buttonOf(host, WORDS.print));
  await expect
    .poll(() => dialog()?.textContent)
    .toContain(WORDS.slipsWithoutPhoto(1));
  expect(prints).toEqual([]);
  expect(photosAsked()).toEqual(["/none/ent_2/photo"]);

  photos.set("ent_2", PHOTO);
  buttonOf(document.body, ENGLISH.retry).click();
  await expect.poll(() => prints).toHaveLength(1);
  expect(prints).toEqual([
    {
      slips: [
        [true, true],
        [true, true],
        [false, true],
      ],
      isAsking: false,
    },
  ]);
  expect(path.mock.calls.flat()).not.toContain("ent_3");
});

test("slips that lack a photo are printed as they are once whoever prints them says so, and not where they leave it", async () => {
  const prints = notedPrints();
  performance.clearResourceTimings();
  const { host } = showScreen(
    <Printed
      codes={[codeOf("ent_1", true), codeOf("ent_2", false)]}
      photo={{ is: "printed", path: (entry) => `/none/${entry}/photo` }}
    />,
  );
  const print = buttonOf(host, WORDS.print);
  print.focus();
  press(print);
  await expect.poll(dialog).not.toBeNull();
  expect(document.activeElement?.textContent).toBe(ENGLISH.cancel);
  buttonOf(document.body, ENGLISH.cancel).click();
  await expect.poll(dialog).toBeNull();
  expect(prints).toEqual([]);
  expect(document.activeElement).toBe(print);

  // The next print asks for it anew.
  settle();
  press(print);
  await expect.poll(photosAsked).toHaveLength(2);
  await expect.poll(dialog).not.toBeNull();
  settle();
  buttonOf(document.body, WORDS.printAnyway).click();
  await expect.poll(() => prints).toHaveLength(1);
  expect(prints).toEqual([
    {
      slips: [
        [false, true],
        [false, true],
      ],
      isAsking: false,
    },
  ]);
});

test("a slip is not drawn again as the photos of others come", async () => {
  const prints = notedPrints();
  const codes = ["ent_1", "ent_2", "ent_3"].map((entry) => codeOf(entry, true));
  const drawing = vi.mocked(qrCodeImage).mock;
  const { host } = showScreen(
    <Printed codes={codes} photo={{ is: "printed", path: () => PHOTO }} />,
  );
  await expect.poll(() => host.querySelectorAll("img")).toHaveLength(6);
  const before = drawing.calls.length;
  press(buttonOf(host, WORDS.print));
  await expect.poll(() => prints).toHaveLength(1);
  // As the photos are asked for, and once all have come.
  expect(drawing.calls.length - before).toBeLessThanOrEqual(2 * codes.length);
});

/** platform/staff-interface/examinations#Somebody else who has started */
test("a code with which somebody writes is replaced as the invigilator says who it is", async () => {
  let isWriting = false;
  const sent: unknown[] = [];
  showCodes({}, {}, {}, "en", (path, body) => {
    if (path.endsWith("/access-code")) {
      sent.push(JSON.parse(body ?? "null"));
      return { entry: BUDI.entry };
    }
    return path.endsWith(`/entries/${BUDI.entry}`)
      ? { attempt_open: isWriting }
      : undefined;
  });
  const name = "Budi Santoso";
  const dialog = page.getByRole("alertdialog");
  const told = dialog.getByText(WORDS.codeInUse);
  const open = async () => {
    await page.getByRole("button", { name: WORDS.replaceCodeOf(name) }).click();
    await expect.element(dialog).toBeVisible();
    settle();
  };
  const confirm = async () => {
    await dialog.getByRole("button", { name: WORDS.replaceCode }).click();
  };

  await open();
  await expect.element(told).not.toBeInTheDocument();
  isWriting = true;
  await confirm();
  await expect.element(told).toBeVisible();
  expect(sent).toEqual([]);
  settle();
  await dialog.getByRole("checkbox", { name: WORDS.stopOther(name) }).click();
  await confirm();
  await expect.poll(() => sent).toEqual([{ include_open_attempt: true }]);

  // Asked anew, it stops nobody unless that is ticked again.
  await open();
  await confirm();
  await expect.element(told).toBeVisible();
  settle();
  await confirm();
  await expect.poll(() => sent).toHaveLength(2);
  expect(sent[1]).toBeNull();
});

/** platform/staff-interface/examinations#Slip of a room with hours of its own */
test("a slip says to come when its room opens, and by when to start there", async () => {
  const at = (hour: number, minute = 0) =>
    new Date(2027, 0, 16, hour, minute).toISOString();
  const host = showCodes(
    { room: "Bandung 2" },
    {
      opens_at: at(8),
      closes_at: at(17),
      rooms: [
        roomWith("Bandung 2", 1, { opens_at: at(13), closes_at: at(13, 30) }),
      ],
    },
  );

  await expect
    .poll(() => host.querySelector(".staff-slips strong ~ strong")?.textContent)
    .toBe(WORDS.slipTimes("13:00", "13:30"));
});
