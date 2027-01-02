import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { Invigilation } from "../../../../src/screens/examinations/invigilation/screen.tsx";
import { ReportScreen } from "../../../../src/screens/examinations/report.tsx";
import { RoomScreen } from "../../../../src/screens/examinations/rooms/room.tsx";
import { shownWindow } from "../../../../src/time/shown.ts";
import { answerRequests, showScreen } from "../../../support.tsx";
import { COORDINATOR, DRAFT, EMPTY_ROOM, roomWith } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;
const REPORT = EXAMINATIONS.report;

/** The two outages of the examination, as the platform tells of them. */
const OUTAGES = [
  { began_at: "2027-01-11T08:10:00Z", ended_at: "2027-01-11T08:12:00Z" },
  { began_at: "2027-01-11T08:50:00Z", ended_at: "2027-01-11T09:20:00Z" },
];

/** The text of `screen`, of the examination published with `of`, once `awaited` is read. */
async function textOf(
  screen: ReactNode,
  of: Partial<ExaminationInFull>,
  awaited: string,
): Promise<string> {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? { ...DRAFT, rooms: [roomWith("Lab 2", 1)], state: "published", ...of }
      : path.includes("/observation/counts")
        ? EMPTY_ROOM
        : { data: [] },
  );
  const { host, show } = showScreen(screen);
  await expect.poll(() => host.textContent).toContain(awaited);
  const text = host.textContent;
  show(null);
  return text;
}

/** platform/outages#Invigilation after an outage */
test.for([
  ["an examination", "Mars", <ExaminationScreen id="exm_1" me={COORDINATOR} />],
  ["a room", "Lab 2", <RoomScreen id="exm_1" name="Lab 2" me={COORDINATOR} />],
  [
    "the invigilation",
    "Mars",
    <Invigilation id="exm_1" me={COORDINATOR} arePhotosHeld={false} />,
  ],
] as const)(
  "the page of %s says when Provatia could not be reached, and that time stood still",
  async ([, title, screen]) => {
    const told = await textOf(
      screen,
      { outages: OUTAGES },
      WORDS.timeStoodStill,
    );
    for (const { began_at: began, ended_at: ended } of OUTAGES) {
      expect(told).toContain(WORDS.wasAway(shownWindow(began, ended, "en")));
    }
    expect(told.split(WORDS.timeStoodStill)).toHaveLength(2);

    expect(await textOf(screen, {}, title)).not.toContain(WORDS.timeStoodStill);
  },
);

/** platform/outages#Report after an outage */
test.for([
  ["whole", "", "09:50:00Z", true],
  ["room in whose hours it fell", "?room=Lab+2", "09:50:00Z", true],
  ["room that was over before it", "?room=Lab+2", "08:40:00Z", false],
  ["room that opened after it", "?room=Lab+3", "09:50:00Z", false],
] as const)(
  "the report of a %s says when Provatia could not be reached where it was then: %s",
  async ([, query, completed, isTold]) => {
    history.replaceState(null, "", query === "" ? "/" : query);
    answerRequests((path) =>
      path.includes("/report")
        ? {
            examination: "exm_1",
            title: "Mars",
            attendance: [
              {
                entry: "ent_1",
                name: "Ani",
                number: 1,
                room: null,
                state: "completed",
                attempts: [
                  {
                    attempt: "att_1",
                    started_at: "2027-01-11T08:30:00Z",
                    completed_at: `2027-01-11T${completed}`,
                  },
                ],
              },
            ],
            happenings: [],
            staff: [],
            signatures: [],
          }
        : path === "/v1/examinations/exm_1"
          ? {
              ...DRAFT,
              state: "closed",
              outages: OUTAGES.slice(1),
              rooms: [
                roomWith("Lab 2", 1),
                {
                  ...roomWith("Lab 3", 1),
                  opens_at: "2027-01-11T09:30:00Z",
                  closes_at: "2027-01-11T10:00:00Z",
                },
              ],
            }
          : { data: [] },
    );
    const { host } = showScreen(<ReportScreen id="exm_1" maySign />);
    await expect.poll(() => host.textContent).toContain(REPORT.unsigned);
    expect(host.textContent.includes(WORDS.timeStoodStill)).toBe(isTold);
    expect(host.textContent.includes(REPORT.nothingHappened)).toBe(!isTold);
  },
);
