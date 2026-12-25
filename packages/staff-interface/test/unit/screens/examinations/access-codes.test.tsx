import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
} from "@provatia/platform-client";
import { afterEach, expect, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { qrCodeImage } from "../../../../src/qr-code.ts";
import { AccessCodeScreen } from "../../../../src/screens/examinations/access-codes.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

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
 * The screen of the codes of a published examination of Budi alone, in
 * `room` where given, with what else `settings` give it.
 */
function showCodes(
  room: string | null = null,
  settings: Partial<ExaminationInFull> = {},
): HTMLElement {
  const examination: ExaminationInFull = {
    ...DRAFT,
    state: "published",
    entries: 1,
    ...settings,
  };
  answerRequests((path) =>
    path.includes("/access-codes")
      ? { data: [{ ...BUDI, room }] }
      : examination,
  );
  const me: Pick<Me, "assignments" | "photos_held" | "roles" | "scopes"> = {
    assignments: [],
    photos_held: false,
    roles: ["invigilator"],
    scopes: ["examinations:write"],
  };
  return showScreen(
    <Toasts>
      <AccessCodeScreen id={examination.id} me={me as Me} />
    </Toasts>,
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

/** platform/staff-interface/examinations#Slip of a room with hours of its own */
test("a slip says to come when its room opens, and by when to start there", async () => {
  const at = (hour: number, minute = 0) =>
    new Date(2027, 0, 16, hour, minute).toISOString();
  const host = showCodes("Bandung 2", {
    opens_at: at(8),
    closes_at: at(17),
    rooms: [{ name: "Bandung 2", entries: 1 }],
    room_hours: [
      { room: "Bandung 2", opens_at: at(13), closes_at: at(13, 30) },
    ],
  });

  await expect
    .poll(() => host.querySelector(".staff-slips strong ~ strong")?.textContent)
    .toBe(WORDS.slipTimes("13:00", "13:30"));
});
