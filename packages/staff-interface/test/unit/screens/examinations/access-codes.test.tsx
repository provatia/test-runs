import "../../../../src/screens/examinations/examinations.css";

import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
} from "@provatia/platform-client";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";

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
  press,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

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
};

/**
 * The screen of the codes of a published examination in `language`: that of
 * Budi alone, with what else `code` gives it, `settings` the examination, and
 * `reach` the invigilator who looks at it.
 */
function showCodes(
  code: Partial<DisclosedAccessCode> = {},
  settings: Partial<ExaminationInFull> = {},
  reach: Partial<Me> = {},
  language: "en" | "id" = "en",
): HTMLElement {
  const examination: ExaminationInFull = {
    ...DRAFT,
    state: "published",
    entries: 1,
    ...settings,
  };
  answerRequests((path) =>
    path.includes("/access-codes")
      ? { data: [{ ...BUDI, ...code }] }
      : examination,
  );
  const me: Pick<Me, "assignments" | "photos_held" | "roles" | "scopes"> = {
    assignments: [],
    photos_held: false,
    roles: ["invigilator"],
    scopes: ["examinations:write"],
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
      {
        rooms: ["Bandung 1", "Bandung 2"].map((name) => ({ name, entries: 1 })),
      },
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
  const host = showCodes({ reference: "0042", room: "Lab 1" }, {}, {}, "id");
  await expect.poll(() => host.textContent).toContain("Budi Santoso");

  press(buttonOf(host, "Unduh"));

  await expect.poll(() => saved.mock.calls.length).toBe(1);
  const workbook = await readWorkbook(saved.mock.calls[0]?.[0] as Blob);
  expect(workbook.map(({ cells }) => cells)).toEqual([
    ["Nomor", "Nama", "Ruang", "Nomor ujian", "Kode akses", "Tautan"],
    ["0042", "Budi Santoso", "Lab 1", "73104", "AAAA BBBB CCCC", LINK],
  ]);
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

/** platform/staff-interface/examinations#Code looked up on the day */
test("a photo is read once the slips are printed, and not as the codes are shown", async () => {
  vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  const print = vi.spyOn(window, "print").mockReturnValue();
  const host = showCodes(
    {},
    {
      opens_at: new Date(Date.now() - 60_000).toISOString(),
      closes_at: new Date(Date.now() + 60_000).toISOString(),
    },
    { photos_held: true, scopes: ["admission:write", "examinations:write"] },
  );
  await expect
    .poll(() => host.querySelectorAll(".staff-slips img"))
    .toHaveLength(2);
  const reads = () =>
    performance
      .getEntriesByType("resource")
      .filter(({ name }) => name.endsWith("/entries/ent_1/photo")).length;
  press(buttonOf(host, WORDS.copyLinkOf("Budi Santoso")));
  await expect
    .poll(() => document.body.textContent)
    .toContain(WORDS.linkCopied("Budi Santoso"));
  expect(reads()).toBe(0);

  press(buttonOf(host, WORDS.print));
  // The server of the tests has no photo, whose slip is printed without one.
  await expect.poll(() => print.mock.calls.length).toBe(1);
  expect(reads()).toBe(1);
});

test("a slip is not drawn again as the photos of others come", async () => {
  const codes = ["ent_1", "ent_2", "ent_3"].map((entry) => ({
    ...BUDI,
    entry,
  }));
  const photo = document.createElement("canvas").toDataURL();
  const onPhotosRead = vi.fn();
  const slips = (areShown: boolean) => (
    <Slips
      codes={codes}
      title="UTBK"
      hoursIn={() => DRAFT}
      photo={areShown ? { is: "printed", path: () => photo } : { is: "none" }}
      isAwaitingPrint
      othersElsewhere={undefined}
      onPhotosRead={onPhotosRead}
    />
  );
  const drawing = vi.mocked(qrCodeImage).mock;
  const { host, show } = showScreen(slips(false));
  await expect.poll(() => host.querySelectorAll("img")).toHaveLength(3);
  const before = drawing.calls.length;
  show(slips(true));
  await expect.poll(() => onPhotosRead.mock.calls.length).toBe(1);
  expect(drawing.calls.length - before).toBe(codes.length);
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
      rooms: [{ name: "Bandung 2", entries: 1 }],
      room_hours: [
        { room: "Bandung 2", opens_at: at(13), closes_at: at(13, 30) },
      ],
    },
  );

  await expect
    .poll(() => host.querySelector(".staff-slips strong ~ strong")?.textContent)
    .toBe(WORDS.slipTimes("13:00", "13:30"));
});
