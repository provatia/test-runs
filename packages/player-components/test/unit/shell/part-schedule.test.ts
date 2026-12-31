import type { AwaitedTestPart } from "@provatia/attempt-controller";
import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import { expect, onTestFinished, test } from "vitest";

import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import type { Locale } from "../../../src/locales/locale.ts";
import type {
  PartScheduleSnapshot,
  ProvatiaPartSchedule,
} from "../../../src/shell/part-schedule.ts";
import "../../../src/shell/part-schedule.ts";
import { directionOf, placeInPage } from "../../placed-item.ts";

/** The part the candidate awaits, which opens at 09:25 in Jakarta. */
const ENGLISH_PART: AwaitedTestPart = {
  identifier: "english",
  title: "Bahasa Inggris",
  number: 2,
  opens_at: "2026-12-19T02:25:00Z",
};

/** The part that closed before the candidate started. */
const MATH = { identifier: "math", title: "Matematika Dasar", number: 1 };

/** The status of an attempt that awaits {@link ENGLISH_PART}. */
const AWAITING = { awaiting_test_part: ENGLISH_PART };

/**
 * A snapshot of an attempt whose position last changed for `positionChange`,
 * of the status `status`, `untilOpening` seconds before the part it awaits
 * opens, 900 where it awaits one.
 */
function snapshot(
  status: NonNullable<PartScheduleSnapshot["status"]> = AWAITING,
  positionChange: PartScheduleSnapshot["positionChange"] = "moved",
  untilOpening = status.awaiting_test_part === undefined ? undefined : 900,
): PartScheduleSnapshot {
  return { positionChange, status, untilOpening };
}

/**
 * The part schedule of `shown`, in `locale` where one is given, once its
 * words have loaded.
 */
async function placed(
  shown: PartScheduleSnapshot,
  locale?: Locale,
): Promise<ProvatiaPartSchedule> {
  const element = document.createElement("provatia-part-schedule");
  element.snapshot = shown;
  if (locale !== undefined) {
    element.locale = locale;
  }
  placeInPage(element);
  await element.updateComplete;
  return element;
}

/** What `element` shows, in words, a paragraph or heading to a line. */
function shown(element: ProvatiaPartSchedule): string {
  return [...(element.shadowRoot?.querySelectorAll("h2, p") ?? [])]
    .map((block) => block.textContent.replace(/\s+/g, " ").trim())
    .filter((text) => text !== "")
    .join("\n");
}

/** What the status region of `element` says. */
function said(element: ProvatiaPartSchedule): string | undefined {
  return element.shadowRoot
    ?.querySelector('[role="status"]')
    ?.textContent.trim();
}

/** Sets the time zone of the device to `timeZone` until the test ends. */
async function inTimeZone(timeZone: string): Promise<void> {
  await chromiumProtocol().send("Emulation.setTimezoneOverride", {
    timezoneId: timeZone,
  });
  onTestFinished(async () => {
    await chromiumProtocol().send("Emulation.setTimezoneOverride", {
      timezoneId: "",
    });
  });
}

/** player/shell#Next part not yet open */
test("while a part is awaited, its title, the time of day it opens on the device, and the time until then are shown", async () => {
  await inTimeZone("Asia/Jakarta");
  expect(shown(await placed(snapshot()))).toBe(
    [
      "Bahasa Inggris",
      "Opens at 09:25 WIB",
      "15:00 until it opens",
      "Its first question appears here by itself as it opens.",
    ].join("\n"),
  );
  expect(shown(await placed(snapshot(), INDONESIAN)).split("\n")).toEqual([
    "Bahasa Inggris",
    "Dibuka pukul 09.25 WIB",
    "Tinggal 15.00 lagi",
    "Soal pertamanya akan muncul sendiri di sini saat bagian ini dibuka.",
  ]);
});

test("a part awaited without a title is named the next part", async () => {
  const { identifier, number, opens_at } = ENGLISH_PART;
  const element = await placed(
    snapshot({ awaiting_test_part: { identifier, number, opens_at } }),
  );
  expect(shown(element).split("\n")[0]).toBe("The next part");
  // The words of the locale are not those of the content.
  expect(element.shadowRoot?.querySelector("bdi")?.hasAttribute("lang")).toBe(
    false,
  );
});

test("a part without a title is said to be open as the next part", async () => {
  const { identifier, number, opens_at } = ENGLISH_PART;
  const element = await placed(
    snapshot({ awaiting_test_part: { identifier, number, opens_at } }),
  );
  element.snapshot = snapshot({}, "test_part_opened");
  await element.updateComplete;
  expect(said(element)).toBe("The next part is open.");
});

/** player/design-system#Arabic name on a right-to-left page */
test("on a right-to-left page, a sentence with the Arabic name of a part reads from left to right", async () => {
  const closed = [{ identifier: "math", title: "الرياضيات", number: 1 }];
  const element = await placed(
    snapshot(
      {
        awaiting_test_part: { ...ENGLISH_PART, title: "القراءة" },
        test_parts_closed_before_start: closed,
      },
      "started",
    ),
  );
  element.dir = "rtl";
  expect(
    directionOf(
      element,
      "Closed before you started: الرياضيات. No time is added for it.",
    ),
  ).toBe("ltr");
  element.snapshot = snapshot({}, "test_part_opened");
  await element.updateComplete;
  expect(directionOf(element, "The part “القراءة” is open.")).toBe("ltr");
});

test("the time until the opening is not announced as it changes, and the opening is, until the candidate moves", async () => {
  const element = await placed(snapshot());
  const left = element.shadowRoot?.querySelector(".left");
  expect(left?.closest('[role="status"], [aria-live]')).toBeNull();
  expect(said(element)).toBe("");
  element.snapshot = snapshot(AWAITING, "moved", 899);
  await element.updateComplete;
  expect(said(element)).toBe("");
  element.snapshot = snapshot({}, "test_part_opened");
  await element.updateComplete;
  expect(said(element)).toBe("The part “Bahasa Inggris” is open.");
  expect(element.shadowRoot?.querySelector("h2")).toBeNull();
  element.snapshot = snapshot({});
  await element.updateComplete;
  expect(said(element)).toBe("");
});

test("the title of a part awaited after the one before ended takes the focus, and not as the attempt opens", async () => {
  const opening = await placed(snapshot(AWAITING, "started"));
  expect(opening.shadowRoot?.activeElement).toBeNull();
  const ended = await placed(snapshot(AWAITING, "time_limit_elapsed"));
  expect(ended.shadowRoot?.activeElement?.localName).toBe("h2");
});

/** player/shell#Candidate who missed a part */
test("the parts that closed before the start are named, with that no time is added for them, until the candidate moves", async () => {
  const element = await placed(
    snapshot({ test_parts_closed_before_start: [MATH] }, "started"),
  );
  expect(shown(element)).toBe(
    "Closed before you started: Matematika Dasar. No time is added for it.",
  );
  element.snapshot = snapshot({ test_parts_closed_before_start: [MATH] });
  await element.updateComplete;
  expect(shown(element)).toBe("");
  expect(
    shown(
      await placed(
        snapshot({
          ...AWAITING,
          test_parts_closed_before_start: [
            MATH,
            { identifier: "logic", number: 2 },
          ],
        }),
        INDONESIAN,
      ),
    ).split("\n")[4],
  ).toBe(
    "Sudah ditutup sebelum Anda mulai: Matematika Dasar dan Bagian 2. Tidak ada tambahan waktu untuk bagian tersebut.",
  );
});
