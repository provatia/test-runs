import type {
  EntryRecord,
  ExaminationInFull,
  Report,
} from "@provatia/platform-client";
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
import { localTimeZone } from "../../../../src/time/time-zone.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  refused,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, roomWith } from "./support.ts";

const WORDS = EXAMINATIONS.report;

/** The examination of the report. */
const CLOSED: ExaminationInFull = { ...DRAFT, state: "closed" };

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
        : CLOSED,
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

/** platform/staff-interface/invigilation#Incident recorded while the report is read */
test("a report that changed since it was read is shown as it is, and signed at the next press alone", async () => {
  const incident = {
    type: "incident.recorded",
    actor: "stf_budi",
    occurred_at: "2027-01-16T03:10:00Z",
    entry: "ent_1",
    incident: { text: "Left without signing out" },
  };
  let happenings: readonly object[] = [];
  let signatures = 0;
  answerRequests((path, _, headers) => {
    const tag = `"${String(happenings.length)}"`;
    if (path.endsWith("/signatures")) {
      if (headers.get("if-match") !== tag) {
        return refused(412, "precondition_failed");
      }
      signatures += 1;
      return {};
    }
    return path.endsWith("/report")
      ? Response.json({ ...REPORT, happenings }, { headers: { etag: tag } })
      : CLOSED;
  });
  const { host } = showScreen(
    <Toasts>
      <ReportScreen id="exm_1" maySign />
    </Toasts>,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.nothingHappened);

  happenings = [incident];
  press(buttonOf(host, WORDS.sign));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.notSigned);
  await expect.poll(() => host.textContent).toContain(incident.incident.text);
  expect(signatures).toBe(0);

  press(buttonOf(host, WORDS.sign));
  await expect.poll(() => host.querySelector("[role=alert]")).toBeNull();
  expect(signatures).toBe(1);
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
      : CLOSED,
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
    return (
      <EntryRecordSection
        loaded={useLoaded<EntryRecord>("/record")}
        unitName={(unit) => unit}
      />
    );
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
        : CLOSED,
  );
  function Record() {
    return (
      <EntryRecordSection
        loaded={useLoaded<EntryRecord>("/record")}
        unitName={(unit) => unit}
      />
    );
  }
  const { host: record } = showScreen(<Record />);
  const { host: report } = showScreen(
    <ReportScreen id="exm_1" maySign={false} />,
  );
  await expect.poll(() => record.querySelector("time")).not.toBeNull();
  await expect.poll(() => report.textContent).toContain("Ani was");
  return { record: record.textContent, report: report.textContent };
}

/** platform/staff-interface/invigilation#Time of seven minutes and a half */
test("the record of an entry and the report say alike how much time was given", async () => {
  for (const [seconds, time] of [
    [60, "1 minute"],
    [450, "7.5 minutes"],
  ] as const) {
    const { record, report } = await recordAndReport([
      {
        type: "attempt.time_granted",
        occurred_at: "2027-01-11T08:30:00Z",
        actor: "assessment_platform",
        entry: "ent_1",
        seconds,
      },
    ]);

    // The time it happened at follows at once.
    expect(record).toContain(`, ${time}11 Jan 2027`);
    expect(report).toContain(`Ani was given ${time}.`);
  }
});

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
      : CLOSED,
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
      : CLOSED,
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
    return (
      <EntryRecordSection
        loaded={useLoaded<EntryRecord>("/record")}
        unitName={(unit) => unit}
      />
    );
  }
  const { host } = showScreen(<Record />);
  const { actors } = ENGLISH;
  const { marking } = EXAMINATIONS;
  await expect
    .poll(() => host.textContent)
    .toContain(`${actors.candidate}, ${marking.question(3)}`);
  expect(host.textContent).toContain(
    `${actors.candidate}, mechanics, 5 minutes`,
  );
});

/** platform/staff-interface/invigilation#Candidate withdrawn before the examination */
test("the report counts who was withdrawn before they began neither among who took it nor who did not", async () => {
  const attempt = {
    attempt: "att_1",
    started_at: "2027-01-16T01:00:00Z",
    completed_at: "2027-01-16T03:04:00Z",
  };
  const attended = [
    { entry: "ent_1", name: "Ani", state: "completed", attempts: [attempt] },
    { entry: "ent_2", name: "Budi", state: "withdrawn", attempts: [attempt] },
    { entry: "ent_3", name: "Citra", state: "withdrawn", attempts: [] },
  ];
  answerRequests((path) =>
    path.endsWith("/report") ? { ...REPORT, attendance: attended } : CLOSED,
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);

  await expect
    .poll(() => host.querySelector("h2")?.textContent)
    .toBe("2 of 2 took it");
  expect(host.querySelectorAll("tbody tr")).toHaveLength(3);
});

/** platform/staff-interface/examinations#Room to which nobody came */
test.each([
  { of: "a room with hours of its own", opens: "2027-01-16T06:00:00Z" },
  { of: "a room without", opens: undefined },
])(
  "the report of $of to which nobody came begins with its day and its time zone",
  async ({ opens }) => {
    answerRequests((path) =>
      path.includes("/report")
        ? { ...REPORT, room: "Bandung 1", attendance: [] }
        : {
            id: "exm_1",
            title: "Mars",
            state: "published",
            opens_at: "2027-01-12T01:00:00Z",
            closes_at: "2027-01-20T09:00:00Z",
            rooms: [
              roomWith(
                "Bandung 1",
                20,
                opens === undefined
                  ? {}
                  : { opens_at: opens, closes_at: "2027-01-16T07:00:00Z" },
              ),
            ],
          },
    );
    history.replaceState(null, "", "?room=Bandung+1");
    onTestFinished(() => history.replaceState(null, "", location.pathname));
    const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);

    const day = shownDate(opens ?? "2027-01-12T01:00:00Z", "en");
    await expect
      .poll(() => host.textContent)
      .toContain(`${day}, ${localTimeZone()}. `);
    expect(host.textContent).not.toContain("The last one finished");
  },
);

/** platform/staff-interface/examinations#Report of a room that is not over */
test("the report of a room that still writes says that it is not there yet", async () => {
  answerRequests((path) =>
    path.includes("/report")
      ? refused(409, "room_not_finished")
      : { id: "exm_1", title: "Mars", state: "published" },
  );
  history.replaceState(null, "", "?room=Bandung+1");
  onTestFinished(() => history.replaceState(null, "", location.pathname));
  const { host } = showScreen(<ReportScreen id="exm_1" maySign />);

  await expect.poll(() => host.textContent).toContain(WORDS.notFinished);
  expect(host.querySelector("h1")?.textContent).toBe(
    WORDS.heading("Bandung 1"),
  );
  expect(host.querySelector("[role=alert]")).toBeNull();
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
  expect(host.textContent).toContain(
    `${shownDate("2027-01-16T03:04:00Z", "en")}, ${localTimeZone()}. The last one`,
  );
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
