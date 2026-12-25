import type { EntryRecord, Report } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import { useLoaded } from "../../../../src/api/loading.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { EntryRecordSection } from "../../../../src/screens/examinations/invigilation/entry-record.tsx";
import { ReportScreen } from "../../../../src/screens/examinations/report.tsx";
import {
  shownClock,
  shownDate,
  shownTime,
} from "../../../../src/time/shown.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";

const WORDS = EXAMINATIONS.report;

/** A closed examination's report, which nobody has signed. */
const REPORT: Report = {
  examination: "exm_1",
  title: "Mars",
  attendance: [],
  happenings: [],
  signatures: [],
};

test("signing the report says that it is signed", async () => {
  answerRequests((path) =>
    path.endsWith("/report")
      ? REPORT
      : path.endsWith("/signatures")
        ? {}
        : { id: "exm_1", title: "Mars", state: "closed" },
  );
  const { host } = showScreen(
    <Toasts>
      <ReportScreen id="exm_1" maySign />
    </Toasts>,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.unsigned);

  press(buttonOf(host, WORDS.sign));

  await expect
    .poll(() => host.querySelector("[role=status]")?.textContent)
    .toContain(WORDS.isSigned);
});

test("time given is said in minutes of the right number", async () => {
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: [
            {
              entry: "ent_1",
              name: "Ani",
              state: "completed",
              room: null,
              attempts: [],
            },
          ],
          happenings: [
            {
              type: "attempt.time_granted",
              occurred_at: "2027-01-11T08:30:00Z",
              entry: "ent_1",
              seconds: 60,
            },
          ],
        }
      : { id: "exm_1", title: "Mars", state: "closed" },
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  await expect
    .poll(() => host.textContent)
    .toContain("Ani was given 1 minute.");
});

/** platform/staff-interface/examinations#Breaks read afterwards */
test("the report says when each break ended and what ended it, and the record calls it a break", async () => {
  const taken = {
    type: "break.taken",
    actor: "candidate",
    occurred_at: "2027-01-11T09:40:00Z",
    entry: "ent_1",
  };
  const at = shownClock("2027-01-11T09:45:00Z", "en");
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: [
            {
              entry: "ent_1",
              name: "Ani",
              state: "completed",
              room: null,
              attempts: [],
            },
          ],
          happenings: ["candidate", "kernel", "stf_1"].map((by) => ({
            ...taken,
            ended_at: "2027-01-11T09:45:00Z",
            ended_by: by,
          })),
        }
      : { id: "exm_1", title: "Mars", state: "closed" },
  );
  const { host, show } = showScreen(
    <ReportScreen id="exm_1" maySign={false} />,
  );
  await expect.poll(() => host.querySelectorAll("ol > li").length).toBe(3);
  const said = [...host.querySelectorAll("ol > li")].map(
    (item) => item.textContent,
  );
  expect(said[0]).toContain(
    `Ani took a break. ${WORDS.breakEnd.byCandidate(at)}`,
  );
  expect(said[1]).toContain(WORDS.breakEnd.byItself(at));
  expect(said[2]).toContain(
    `${WORDS.breakEnd.byStaff(at)} ${ENGLISH.actors.colleague}.`,
  );

  const record: EntryRecord = {
    entry: "ent_1",
    happenings: [
      {
        type: "suspended",
        reason: "break",
        actor: "candidate",
        occurred_at: "2027-01-11T09:40:00Z",
      },
      {
        type: "resumed",
        reason: "break",
        actor: "kernel",
        occurred_at: "2027-01-11T09:45:00Z",
      },
    ],
  };
  answerRequests(() => record);
  function Shown() {
    return <EntryRecordSection loaded={useLoaded<EntryRecord>("/record")} />;
  }
  show(<Shown />);
  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.incidents.breaks.suspended);
  expect(host.textContent).toContain(EXAMINATIONS.incidents.breaks.resumed);
});

/** The record of Ani's entry and the report, once each tells `happenings`. */
async function recordAndReport(happenings: readonly object[]) {
  answerRequests((path) =>
    path.endsWith("/record")
      ? { happenings }
      : path.endsWith("/report")
        ? {
            ...REPORT,
            attendance: [{ entry: "ent_1", name: "Ani", attempts: [] }],
            happenings,
          }
        : { id: "exm_1", title: "Mars", state: "closed" },
  );
  function Record() {
    return <EntryRecordSection loaded={useLoaded<EntryRecord>("/record")} />;
  }
  const { host: record } = showScreen(<Record />);
  const { host: report } = showScreen(
    <ReportScreen id="exm_1" maySign={false} />,
  );
  await expect.poll(() => record.querySelector("time")).not.toBeNull();
  await expect.poll(() => report.textContent).toContain("Ani was");
  return { record: record.textContent, report: report.textContent };
}

/** platform/staff-interface/examinations#Move read afterwards */
test("the record of an entry moved and the report name the examination it went to, and why", async () => {
  const { record, report } = await recordAndReport([
    {
      type: "entry.moved",
      occurred_at: "2027-01-11T09:20:00Z",
      actor: "assessment_platform",
      entry: "ent_1",
      moved: { to_title: "Mars, make-up", reason: "Taken ill, 09:20" },
    },
  ]);

  expect(record).toContain(EXAMINATIONS.incidents.types["entry.moved"]);
  expect(record).toContain("Mars, make-up: Taken ill, 09:20");
  expect(report).toContain("Ani was moved to Mars, make-up: Taken ill, 09:20");
});

test("the report says who was refused, apart from who had not started in time", async () => {
  const refused = {
    type: "entry.refused",
    occurred_at: "2027-01-11T08:10:00Z",
    entry: "ent_1",
  };
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: [
            { entry: "ent_1", name: "Ani", state: "refused", attempts: [] },
          ],
          happenings: [
            { ...refused, actor: "stf_1" },
            { ...refused, actor: "assessment_platform" },
          ],
        }
      : { id: "exm_1", title: "Mars", state: "closed" },
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  await expect.poll(() => host.querySelectorAll("ol > li").length).toBe(2);

  const said = [...host.querySelectorAll("ol > li")].map(
    (item) => item.textContent,
  );
  expect(said[0]).toContain("Ani was refused.");
  expect(said[1]).toContain("Ani had not started when admission ended.");
  expect(host.querySelector("tbody tr")?.textContent).toContain(
    WORDS.states.refused,
  );
});

test("the record of an entry withdrawn and reinstated and the report say why, where a reason was given", async () => {
  const happening = {
    occurred_at: "2027-01-11T09:20:00Z",
    actor: "assessment_platform",
    entry: "ent_1",
  };
  const { record, report } = await recordAndReport([
    {
      ...happening,
      type: "entry.withdrawn",
      stated_reason: "Another person in the recording of 09:14",
    },
    { ...happening, type: "entry.reinstated" },
  ]);

  expect(record).toContain(EXAMINATIONS.incidents.types["entry.withdrawn"]);
  expect(record).toContain("Another person in the recording of 09:14");
  expect(record).toContain(EXAMINATIONS.incidents.types["entry.reinstated"]);
  expect(report).toContain(
    "Ani was withdrawn: Another person in the recording of 09:14",
  );
  expect(report).toContain("Ani was reinstated.");
});

test("the report gives the day of an attempt's end only where it ended on another", async () => {
  const attended = (entry: string, completed: string) => ({
    entry,
    name: entry,
    state: "completed",
    room: null,
    attempts: [
      {
        attempt: `att_${entry}`,
        started_at: "2027-01-11T03:05:00Z",
        completed_at: completed,
      },
    ],
  });
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: [
            attended("Ani", "2027-01-11T04:31:00Z"),
            attended("Budi", "2027-01-13T04:31:00Z"),
          ],
        }
      : { id: "exm_1", title: "Mars", state: "closed" },
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  const ends = () =>
    [...host.querySelectorAll("tbody tr")].map(
      (row) => row.lastElementChild?.textContent,
    );
  await expect
    .poll(ends)
    .toEqual([
      shownClock("2027-01-11T04:31:00Z", "en"),
      shownTime("2027-01-13T04:31:00Z", "en"),
    ]);
});

test("the record parts who did something from what it was done to", async () => {
  answerRequests(() => ({
    happenings: [
      {
        type: "time_granted",
        occurred_at: "2027-01-11T09:20:00Z",
        actor: "candidate",
        unit: "mechanics",
        seconds: 300,
      },
      {
        type: "item_viewed",
        occurred_at: "2027-01-11T09:21:00Z",
        actor: "candidate",
        number: 3,
      },
    ],
  }));
  function Record() {
    return <EntryRecordSection loaded={useLoaded<EntryRecord>("/record")} />;
  }
  const { host } = showScreen(<Record />);
  const { actors } = ENGLISH;
  const { incidents, marking } = EXAMINATIONS;
  await expect
    .poll(() => host.textContent)
    .toContain(`${actors.candidate}, ${marking.question(3)}`);
  expect(host.textContent).toContain(
    `${actors.candidate}, mechanics, ${incidents.minutesGiven("5")}`,
  );
});

/** platform/staff-interface/examinations#Room signed on a phone */
test("the report of a room begins with who did not take it, and is signed for that room", async () => {
  const attended = (number: number, name: string, state: string) => ({
    entry: `ent_${String(number)}`,
    number,
    name,
    reference: `2027-000${String(number)}`,
    room: "Bandung 1",
    state,
    attempts:
      state === "completed"
        ? [
            {
              attempt: "att_1",
              started_at: "2027-01-16T01:00:00Z",
              completed_at: "2027-01-16T03:04:00Z",
            },
          ]
        : [],
  });
  const sent: unknown[] = [];
  const asked = answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
    }
    return path.includes("/report")
      ? {
          ...REPORT,
          room: "Bandung 1",
          attendance: [
            attended(1, "Ani", "completed"),
            attended(2, "Citra", "refused"),
            attended(3, "Budi", "absent"),
          ],
        }
      : { id: "exm_1", title: "Mars", state: "published" };
  });
  history.replaceState(null, "", "?room=Bandung+1");
  onTestFinished(() => history.replaceState(null, "", location.pathname));
  const { host } = showScreen(
    <Toasts>
      <ReportScreen id="exm_1" maySign />
    </Toasts>,
  );

  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(WORDS.heading("Bandung 1"));
  expect(asked()).toContain("/v1/examinations/exm_1/report?room=Bandung+1");
  expect(host.textContent).toContain(shownDate("2027-01-16T03:04:00Z", "en"));
  expect(host.querySelector("h2")?.textContent).toBe("2 of 3 did not take it");
  expect(
    [...host.querySelectorAll("section:first-of-type li")].map(
      (row) => row.textContent,
    ),
  ).toEqual(["Budi2027-0003Absent", "Citra2027-0002Refused"]);
  const list = host.querySelector("details");
  expect(list?.open).toBe(false);
  expect(list?.querySelector("summary")?.textContent).toBe(
    "Attendance list, 3 candidates",
  );
  expect(
    [...host.querySelectorAll("tbody th")].map((cell) => cell.textContent),
  ).toEqual(["2027-0001", "2027-0003", "2027-0002"]);
  expect(host.textContent).toContain(WORDS.ofRoomAlone);
  dispatchEvent(new Event("beforeprint"));
  expect(list?.open).toBe(true);

  press(buttonOf(host, WORDS.sign));

  await expect
    .poll(() => sent)
    .toEqual([
      ["/v1/examinations/exm_1/report/signatures", { room: "Bandung 1" }],
    ]);
});
