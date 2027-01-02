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
import { timeZoneName } from "@provatia/player-components/time-zone";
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
  staff: [],
  signatures: [],
};

/** The lines of what happened that `host` shows. */
function linesIn(host: HTMLElement): readonly Element[] {
  return [
    ...host.querySelectorAll(
      `table[aria-label="${WORDS.happenings}"] tbody > tr`,
    ),
  ];
}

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

/** platform/staff-interface/invigilation#Section cut short for two of a room */
test("the report names each section that a failure cut short, and for whom, in place of saying that nothing was recorded", async () => {
  const attended = (
    entry: string,
    name: string,
    cutShort: readonly string[],
  ) => ({
    entry,
    name,
    number: 1,
    room: null,
    state: "completed" as const,
    attempts: [
      {
        attempt: `att_${entry}`,
        started_at: "2027-01-16T02:00:00Z",
        completed_at: "2027-01-16T03:00:00Z",
        ...(cutShort.length === 0 ? {} : { sections_cut_short: cutShort }),
      },
    ],
  });
  const attendance = [
    attended("ent_1", "Ani", ["S1"]),
    attended("ent_2", "Budi", ["S1"]),
    attended("ent_3", "Citra", []),
  ];
  answerRequests((path) =>
    path.endsWith("/report")
      ? { ...REPORT, attendance }
      : path.startsWith("/v1/tests/")
        ? { parts: [{ sections: [{ identifier: "S1", title: "Planets" }] }] }
        : {
            id: "exm_1",
            title: "Mars",
            state: "closed",
            rooms: [],
            test: "tst_1",
          },
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign />);

  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.cutShort("Planets", "Ani and Budi"));
  expect(host.textContent).not.toContain(WORDS.nothingHappened);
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

/** platform/staff-interface/invigilation#Power cut in a room of three */
test("the report tells what was done to several at once in one line, by whom, and whom the close found writing", async () => {
  const entries = ["Ani", "Budi", "Citra"].map((name, index) => ({
    entry: `ent_${String(index)}`,
    name,
    state: "completed",
    room: "Lab 1",
    attempts: [],
  }));
  /** What `actor` did to those named from `minute` on, a second apart. */
  const done = (
    type: string,
    minute: string,
    actor: string,
    named = ["Ani", "Budi", "Citra"],
    more: object = {},
  ) =>
    entries
      .filter(({ name }) => named.includes(name))
      .map(({ entry }, second) => ({
        type,
        actor,
        entry,
        occurred_at: `2027-01-11T08:${minute}:0${String(second)}Z`,
        ...more,
      }));
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: entries,
          staff: [
            { id: "stf_ratna", name: "Ratna Sari" },
            { id: "stf_dewi", name: "Dewi Lestari" },
          ],
          happenings: [
            ...done("attempt.suspended", "05", "stf_ratna"),
            ...done("attempt.suspended", "06", "stf_dewi", ["Ani", "Budi"]),
            ...done("attempt.time_granted", "12", "stf_ratna", undefined, {
              seconds: 300,
            }),
            ...done("attempt.time_granted", "12", "stf_ratna", ["Citra"], {
              seconds: 600,
            }),
            ...done("attempt.terminated", "13", "stf_ratna", ["Ani"], {
              stated_reason: "A second telephone on the desk",
            }),
            ...done("examination.closed", "14", "stf_dewi", ["Budi"]),
            ...done("examination.closed", "15", "stf_dewi", ["Citra"]),
            {
              type: "examination.closed",
              actor: "stf_dewi",
              occurred_at: "2027-01-11T08:16:00Z",
            },
          ],
        }
      : CLOSED,
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  await expect.poll(() => linesIn(host)).not.toHaveLength(0);

  const lines = linesIn(host);
  const said = lines.map((line) =>
    [...line.children].map(({ textContent }) =>
      textContent.replace(EXAMINATIONS.absences.who, " "),
    ),
  );
  /** The minute `minute` as a line shows it. */
  const at = (minute: string) =>
    shownTime(`2027-01-11T08:${minute}:00Z`, "en", "minute");
  expect(said).toEqual([
    [at("05"), "3 people were paused. Ani, Budi, Citra", "Ratna Sari"],
    [at("06"), "2 people were paused. Ani, Budi", "Dewi Lestari"],
    [at("12"), "3 people were given 5 minutes. Ani, Budi, Citra", "Ratna Sari"],
    [at("12"), "Citra was given 10 minutes.", "Ratna Sari"],
    [
      at("13"),
      "The examination of Ani was ended, for misconduct: A second telephone on the desk",
      "Ratna Sari",
    ],
    [
      at("14"),
      "The examination was closed while 2 people were still writing. Budi, Citra",
      "Dewi Lestari",
    ],
  ]);
  const [names] = lines[0]?.getElementsByTagName("details") ?? [];
  expect(names?.open).toBe(false);
  dispatchEvent(new Event("beforeprint"));
  expect(names?.open).toBe(true);
});

/** platform/staff-interface/invigilation#Network gone in the report and in a record */
test("the report tells in one line who had no connection from one minute to another, and the record since when", async () => {
  const cutOff = (entry: string, from: string, until: string, by?: string) => ({
    type: "attempt.cut_off",
    actor: "candidate",
    entry,
    occurred_at: `2027-01-11T09:${from}Z`,
    ended_at: `2027-01-11T09:${until}Z`,
    ...(by === undefined ? {} : { ended_by: by }),
  });
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: ["Ani", "Budi", "Citra"].map((name, place) => ({
            entry: `ent_${String(place)}`,
            name,
            state: "completed",
            room: null,
            attempts: [],
          })),
          happenings: [
            cutOff("ent_0", "12:05", "21:10", "candidate"),
            cutOff("ent_1", "12:40", "21:50", "candidate"),
            cutOff("ent_2", "12:50", "21:20"),
          ],
        }
      : CLOSED,
  );
  const { host, show } = showScreen(
    <ReportScreen id="exm_1" maySign={false} />,
  );
  await expect.poll(() => linesIn(host).length).toBe(2);
  const said = linesIn(host).map((line) => line.textContent);
  const at = (time: string) => shownClock(`2027-01-11T09:${time}:00Z`, "en");
  expect(said[0]).toContain(`2 people had no connection until ${at("21")}.`);
  expect(said[0]).toContain("Ani, Budi");
  expect(said[1]).toContain(
    `Citra had no connection until at least ${at("21")}.`,
  );

  const record: EntryRecord = {
    entry: "ent_0",
    happenings: [
      {
        type: "reconnected",
        actor: "candidate",
        occurred_at: "2027-01-11T09:21:10Z",
        last_heard_at: "2027-01-11T09:12:05Z",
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
    .toContain(EXAMINATIONS.incidents.types.reconnected);
  expect(host.textContent).toContain(
    EXAMINATIONS.invigilation.isCutOff(at("12")),
  );
});

/** platform/staff-interface/invigilation#Done again within a minute */
test("the report gives what was done to one candidate again a line of its own, in the order it was done", async () => {
  const [ani, budi] = ["Ani", "Budi"];
  /** What was done to those named, each time a second after the last. */
  const DONE = [
    ["attempt.time_granted", ani],
    ["attempt.time_granted", ani],
    ["attempt.suspended", ani],
    ["attempt.resumed", ani],
    ["attempt.suspended", ani],
    ["attempt.suspended", budi],
  ] as const;
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: [ani, budi].map((name) => ({
            entry: `ent_${name}`,
            name,
            state: "completed",
            room: null,
            attempts: [],
          })),
          happenings: DONE.map(([type, name], second) => ({
            type,
            actor: "stf_ratna",
            entry: `ent_${name}`,
            occurred_at: `2027-01-11T08:05:0${String(second)}Z`,
            ...(type === "attempt.time_granted" ? { seconds: 300 } : {}),
          })),
        }
      : CLOSED,
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  await expect.poll(() => linesIn(host)).not.toHaveLength(0);

  expect(
    linesIn(host).map((line) =>
      line.children[1]?.textContent.replace(EXAMINATIONS.absences.who, " "),
    ),
  ).toEqual([
    "Ani was given 5 minutes.",
    "Ani was given 5 minutes.",
    "Ani was paused.",
    "Ani was no longer paused.",
    "2 people were paused. Ani, Budi",
  ]);
});

/** platform/staff-interface/invigilation#Closed while nobody writes */
test("the report says who closed the examination where nobody was writing", async () => {
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          staff: [{ id: "stf_dewi", name: "Dewi Lestari" }],
          happenings: [
            {
              type: "examination.closed",
              actor: "stf_dewi",
              occurred_at: "2027-01-11T08:16:00Z",
            },
          ],
        }
      : CLOSED,
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  await expect
    .poll(() => linesIn(host)[0]?.textContent)
    .toContain("The examination was closed.Dewi Lestari");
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
  await expect.poll(() => linesIn(host).length).toBe(3);
  const said = linesIn(host).map((item) => item.textContent);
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
      {
        type: "suspended",
        reason: "outage",
        actor: "kernel",
        occurred_at: "2027-01-11T09:50:00Z",
      },
      {
        type: "resumed",
        reason: "outage",
        actor: "kernel",
        occurred_at: "2027-01-11T09:55:00Z",
      },
      {
        type: "suspended",
        reason: "break",
        actor: "stf_ratna",
        occurred_at: "2027-01-11T10:00:00Z",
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
    .toContain(EXAMINATIONS.incidents.pauses.break.suspended);
  const { pauses, types } = EXAMINATIONS.incidents;
  for (const title of [
    pauses.break.givenBack,
    pauses.break.resumed,
    pauses.outage.suspended,
    pauses.outage.resumed,
  ]) {
    expect(host.textContent).toContain(title);
  }
  expect(host.textContent).not.toContain(types.suspended);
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

/** platform/staff-interface/invigilation#Fire alarm in the report and in a record */
test("the report and a record tell once what happened to everybody, and to whom", async () => {
  const at = { occurred_at: "2027-01-11T08:30:00Z", actor: "lti_tool" };
  const { record, report } = await recordAndReport([
    { ...at, type: "entry.refused", entry: "ent_1" },
    { ...at, type: "incident.recorded", incident: { text: "Fire alarm" } },
    {
      ...at,
      type: "incident.recorded",
      incident: { text: "Power cut", room: "Lab 2" },
    },
  ]);

  const whole = EXAMINATIONS.incidents.wholeExamination;
  expect(report.split(`${whole}: Fire alarm`)).toHaveLength(2);
  expect(report).toContain("Lab 2: Power cut");
  expect(record).toContain(`, ${whole}Fire alarm`);
  expect(record).toContain(", Lab 2Power cut");
});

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

/** platform/staff-interface/invigilation#Nobody there to admit */
test("the report says who was refused, apart from who had not started in time", async () => {
  const refusal = (entry: string, actor: string, minute: number) => ({
    type: "entry.refused",
    occurred_at: `2027-01-11T08:${String(minute)}:00Z`,
    entry,
    actor,
  });
  answerRequests((path) =>
    path.endsWith("/report")
      ? {
          ...REPORT,
          attendance: ["Ani", "Budi", "Citra"].map((name) => ({
            entry: name,
            name,
            state: "refused",
            attempts: [],
          })),
          happenings: [
            refusal("Ani", "stf_1", 10),
            refusal("Citra", "stf_1", 20),
            refusal("Budi", "assessment_platform", 30),
            refusal("Citra", "assessment_platform", 40),
          ],
        }
      : CLOSED,
  );
  const { host } = showScreen(<ReportScreen id="exm_1" maySign={false} />);
  await expect
    .poll(() => linesIn(host).map((item) => item.textContent))
    .toEqual([
      expect.stringContaining("Ani was refused."),
      expect.stringContaining("Citra was refused."),
      expect.stringContaining("Budi had not started when admission ended."),
      expect.stringContaining("Citra had not started when admission ended."),
    ]);

  const states = [
    `Ani${WORDS.states.refused}`,
    `Budi${WORDS.unstarted}`,
    `Citra${WORDS.unstarted}`,
  ];
  const attendance = host.querySelector("section") ?? host;
  for (const rows of ["li", "tbody tr"]) {
    expect(
      [...attendance.querySelectorAll(rows)].map((row) => row.textContent),
    ).toEqual(states);
  }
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

/** platform/staff-interface/invigilation#Record of a candidate cut off by the close */
test("the record parts who did something from what it was done to, and a close from an end for misconduct", async () => {
  answerRequests(() => ({
    happenings: [
      {
        type: "terminated",
        occurred_at: "2027-01-11T09:18:00Z",
        actor: "stf_1",
      },
      {
        type: "examination.closed",
        occurred_at: "2027-01-11T09:19:00Z",
        actor: "stf_1",
      },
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
  // The last thing that happened stands first.
  const said = host.textContent;
  const [closed, ended] = [
    said.indexOf("The examination was closed"),
    said.indexOf("Ended for misconduct"),
  ];
  expect(closed).toBeGreaterThan(0);
  expect(ended).toBeGreaterThan(closed);
});

/**
 * platform/staff-interface/invigilation#Objection to a score from elsewhere
 * platform/staff-interface/invigilation#Score that came from another examination
 */
test("a change of additional time stands in the record with the time before it, and each score given with its reason", async () => {
  const happened = {
    occurred_at: "2027-01-10T09:18:00Z",
    actor: "candidate",
  };
  const changed = {
    ...happened,
    type: "entry.additional_time_set",
    unit: "mechanics",
  };
  const given = { ...happened, type: "entry.score_given", outcome: "SKD" };
  answerRequests(() => ({
    entry: "ent_1",
    happenings: [
      { ...changed, seconds: 3600 },
      { ...changed, seconds: 600, former_seconds: 3600 },
      { ...changed, former_seconds: 600 },
      { ...given, score: 350.25 },
      { ...given, stated_reason: "Mistyped" },
      { ...given, score: 398, taken_along_from: "TKA, day 1" },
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
  const said = () =>
    [...host.querySelectorAll(".provatia-row-note")].map(
      ({ textContent }) => textContent,
    );
  const { candidate } = ENGLISH.actors;
  await expect
    .poll(said)
    .toEqual([
      `${candidate}, SKD, 398, taken along from TKA, day 1`,
      `${candidate}, SKD, noneMistyped`,
      `${candidate}, SKD, 350.25`,
      `${candidate}, mechanics, none, instead of 10 minutes`,
      `${candidate}, mechanics, 10 minutes, instead of 1 hour`,
      `${candidate}, mechanics, 1 hour`,
    ]);
  expect(host.textContent).toContain("Additional time changed");
  expect(host.textContent).toContain("Given a score from outside the test");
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
      .toContain(`${day}, ${timeZoneName("en")}. `);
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
    `${shownDate("2027-01-16T03:04:00Z", "en")}, ${timeZoneName("en")}. The last one`,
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
