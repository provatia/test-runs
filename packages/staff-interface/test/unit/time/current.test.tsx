/** Screens on a device whose clock is wrong. */
import type { Scope } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { App } from "../../../src/app.tsx";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { Invigilation } from "../../../src/screens/examinations/invigilation/screen.tsx";
import { Examinations } from "../../../src/screens/examinations/list.tsx";
import { currentTime, takeTime } from "../../../src/time/current.ts";
import { minutesSince, shownEnd } from "../../../src/time/shown.ts";
import {
  EMPTY_ROOM,
  listed,
  roomWith,
} from "../screens/examinations/support.ts";
import { answerRequests, showScreen } from "../../support.tsx";

const HOUR_MILLISECONDS = 3_600_000;

/** 13:05 on the day of the examination, by the assessment platform. */
const PRESENT = new Date(2027, 0, 16, 13, 5);

/** An examination open from 13:00 to 13:30, in a room of 20. */
const MARS = listed("Mars", 16, {
  opens_at: new Date(2027, 0, 16, 13).toISOString(),
  closes_at: new Date(2027, 0, 16, 13, 30).toISOString(),
  admitted_by: "invigilator",
  entries_waiting: 3,
});

/**
 * Sets the device's clock `hours` ahead of the assessment platform's, which
 * answers a request for a path with what `answer` gives for it.
 */
function onDeviceAhead(hours: number, answer: (path: string) => unknown): void {
  vi.useFakeTimers({
    toFake: ["Date"],
    now: PRESENT.getTime() + hours * HOUR_MILLISECONDS,
  });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  answerRequests((path) =>
    Response.json(answer(path), { headers: { Date: PRESENT.toUTCString() } }),
  );
}

/** platform/staff-interface/accessibility#Invigilator's computer an hour ahead */
test.for([1, -1])(
  "a room is called over by the platform's time, on a device %i hours ahead",
  async (hours) => {
    onDeviceAhead(hours, (path) =>
      path.includes("/observation/counts")
        ? { ...EMPTY_ROOM, absent: 20, still_to_come: 20 }
        : path.includes("/observation")
          ? { data: [] }
          : {
              ...MARS,
              covers_every_entry: false,
              rooms: [roomWith("Lab 1", 20)],
            },
    );
    const scopes: readonly Scope[] = ["invigilation:read"];

    const { host } = showScreen(
      <Invigilation
        id={MARS.id}
        me={{ assignments: [], roles: [], scopes }}
        arePhotosHeld={false}
      />,
    );

    await expect
      .poll(() => host.querySelector("h1")?.textContent)
      .toBe(EXAMINATIONS.invigilation.stillToCome(20));
  },
);

/** platform/staff-interface/accessibility#Invigilator's computer an hour ahead */
test.for([1, -1])(
  "an examination in which three wait is said to be open, on a device %i hours ahead",
  async (hours) => {
    const words = EXAMINATIONS.examinations;
    onDeviceAhead(hours, (path) => ({
      data: path.includes("state=published") ? [MARS] : [],
    }));

    const { host } = showScreen(
      <Examinations scopes={["invigilation:read"]} />,
    );

    await expect
      .poll(() => host.textContent)
      .toContain(words.openUntil(shownEnd(MARS.closes_at, "en")));
    expect(host.textContent).not.toContain(words.nothingNow);
  },
);

/** platform/staff-interface/accessibility#New examination on a computer three days ahead */
test("a new examination opened by its address is proposed for the next weekday by the platform's time", async () => {
  onDeviceAhead(72, (path) =>
    path === "/v1/me"
      ? {
          id: "stf_ani",
          email_address: "ani@example.org",
          display_name: "Ani Wulandari",
          roles: ["coordinator"],
          scopes: ["examinations:read", "examinations:write"],
          locale: "en",
          photos_held: false,
          assignments: [],
        }
      : { data: [] },
  );
  window.history.replaceState(null, "", "/examinations/new");
  onTestFinished(() => {
    window.history.replaceState(null, "", "/");
  });

  const { host } = showScreen(<App />);

  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.examinations.startsUntil("Mon 18 Jan, 11:00"));
});

test("a wait is counted by the platform's time, of which the second it states has passed", () => {
  onDeviceAhead(72, () => null);
  takeTime(PRESENT.toUTCString());
  expect(currentTime()).toBe(PRESENT.getTime() + 1000);
  expect(minutesSince(MARS.opens_at)).toBe(5);
});
