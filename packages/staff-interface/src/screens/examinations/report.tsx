/**
 * The report of a closed examination, or of a room of it that is over, as
 * its staff read, print, and sign it: who did not take it, the attendance
 * list, what happened in the order of time, and the signatures, each saying
 * whether the report still holds what was signed.
 */
import type { ExaminationInFull, Report } from "@provatia/platform-client";
import { type ReactNode, useEffect, useRef } from "react";

import { ActorName, useActorNames } from "../../api/actor-names.tsx";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Row, Rows, Table } from "../../components/index.ts";
import { byName } from "../../language/by-name.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useQuery } from "../../navigation/routing.tsx";
import {
  shownClock,
  shownDate,
  shownDay,
  shownMinutes,
  shownTime,
} from "../../time/shown.ts";
import { localTimeZone } from "../../time/time-zone.ts";
import { MINUTE_SECONDS } from "../../time/units.ts";
import { useToast } from "../../toast.tsx";
import { movedText } from "./invigilation/entry-record.tsx";
import { hoursOf, reportOf } from "./rooms/rooms.ts";

/** When the break `happening` ended, and what ended it. */
function BreakEnd({
  happening: { ended_at: end, ended_by: by },
}: {
  readonly happening: Report["happenings"][number];
}): ReactNode {
  const words = examinationsStrings.useStrings().report.breakEnd;
  const language = useLanguage();
  const names = useActorNames();
  if (end === undefined || by === undefined) {
    return null;
  }
  const at = shownClock(end, language);
  return by === "candidate" ? (
    ` ${words.byCandidate(at)}`
  ) : by === "kernel" || by === "assessment_platform" ? (
    ` ${words.byItself(at)}`
  ) : (
    <>
      {` ${words.byStaff(at)} `}
      <ActorName actor={by} names={names} />.
    </>
  );
}

/**
 * The report of the examination `id`, or of the room of it that the address
 * names, signed by who `maySign`.
 */
export function ReportScreen({
  id,
  maySign,
}: {
  readonly id: string;
  readonly maySign: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().report;
  const language = useLanguage();
  const room = useQuery().get("room") ?? undefined;
  const path = `/v1/examinations/${id}`;
  const list = useRef<HTMLDetailsElement>(null);
  // A list on paper is not pressed open.
  useEffect(() => {
    const open = () => {
      if (list.current !== null) {
        list.current.open = true;
      }
    };
    addEventListener("beforeprint", open);
    return () => removeEventListener("beforeprint", open);
  }, []);
  const examination = useLoaded<ExaminationInFull>(path);
  const state = examination.value?.state;
  // The report of the whole is there once it is closed; that of a room is
  // refused until the room is over.
  const reportPath = `${path}${reportOf(room)}`;
  const report = useLoaded<Report>(
    room !== undefined || state === "closed" ? reportPath : undefined,
  );
  const signing = useOperation();
  const say = useToast();
  const parent = {
    to: `/examinations/${id}`,
    title: examination.value?.title ?? words.examination,
  };
  if (room === undefined && state !== undefined && state !== "closed") {
    return (
      <Page title={words.title} parent={parent}>
        <p>{words.notClosed}</p>
      </Page>
    );
  }
  if (report.refusal?.problem?.code === "room_not_finished") {
    return (
      <Page title={words.heading(room ?? "")} parent={parent}>
        <p>{words.notFinished}</p>
      </Page>
    );
  }
  if (report.value === undefined) {
    return (
      <UnreadPage
        title={room === undefined ? words.title : words.heading(room)}
        parent={parent}
        refusal={examination.refusal ?? report.refusal}
      />
    );
  }
  const { attendance, happenings, signatures, title } = report.value;
  const time = (instant: string | null | undefined) =>
    instant === null || instant === undefined
      ? ""
      : shownTime(instant, language, "minute");
  /** When `attempts` ended, with the day where they began on another. */
  const ended = (attempts: Report["attendance"][number]["attempts"]) => {
    const from = attempts[0]?.started_at;
    const until = attempts.at(-1)?.completed_at;
    return from !== undefined &&
      until !== undefined &&
      until !== null &&
      shownDay(from, language) === shownDay(until, language)
      ? shownClock(until, language)
      : time(until);
  };
  const [last] = attendance
    .flatMap((attended) => attended.attempts)
    .flatMap(({ completed_at: end }) => (end === null ? [] : [end]))
    .toSorted()
    .toReversed();
  // Where nobody finished, its day is that on which they could have begun.
  const day =
    last ??
    (examination.value && hoursOf(examination.value, room ?? null).opens_at);
  const names = new Map(
    attendance.map((attended) => [
      attended.entry,
      attended.name ?? words.number(attended.number ?? 0),
    ]),
  );
  // The numbers of entries, in whose order the report comes, are random.
  const everyone = byName(
    attendance,
    ({ entry }) => names.get(entry) ?? "",
    language,
  );
  // Who was withdrawn before they began neither took it nor missed it.
  const expected = everyone.filter(
    ({ state, attempts }) => state !== "withdrawn" || attempts.length > 0,
  );
  const missing = expected.filter(
    (attended) => attended.state === "absent" || attended.state === "refused",
  );
  const whoMissed = words.missing(missing.length, expected.length);
  /** Signs the report as it is shown; one changed since is shown instead. */
  const sign = async () => {
    const signed = await signing.send("POST", `${path}/report/signatures`, {
      changes: report,
      ...(room === undefined ? {} : { body: { room } }),
    });
    if (signed !== undefined) {
      say(words.isSigned);
      report.reload();
    }
  };
  return (
    <Page
      title={words.title}
      heading={words.heading(room ?? title)}
      parent={{ to: `/examinations/${id}`, title }}
      lead={
        day === undefined ? undefined : (
          <p>
            {`${shownDate(day, language)}, ${localTimeZone()}. `}
            {last === undefined
              ? null
              : words.finishedAt(shownClock(last, language))}
          </p>
        )
      }
      actions={
        <Button variant="text" onPress={() => print()}>
          {words.print}
        </Button>
      }
    >
      <section className="staff-section">
        <h2>{whoMissed}</h2>
        {missing.length === 0 ? null : (
          <Rows
            label={whoMissed}
            rows={missing}
            rowKey={(attended) => attended.entry}
          >
            {(attended) => (
              <Row
                title={names.get(attended.entry)}
                value={words.states[attended.state]}
              >
                {attended.reference}
              </Row>
            )}
          </Rows>
        )}
        <details className="staff-details" ref={list} open={room === undefined}>
          <summary>{words.attendance(attendance.length)}</summary>
          <Table
            label={words.attendance(attendance.length)}
            columns={[
              {
                id: "number",
                name: words.numberColumn,
                isRowHeader: true,
                cell: (attended) =>
                  attended.reference ?? String(attended.number ?? ""),
              },
              {
                id: "name",
                name: words.name,
                cell: (attended) => attended.name ?? "",
              },
              {
                id: "room",
                name: words.room,
                cell: (attended) => attended.room ?? "",
              },
              {
                id: "state",
                name: words.state,
                cell: (attended) =>
                  attended.moved_to === undefined
                    ? words.states[attended.state]
                    : words.movedTo(attended.moved_to.title),
              },
              {
                id: "started",
                name: words.started,
                cell: (attended) => time(attended.attempts[0]?.started_at),
              },
              {
                id: "completed",
                name: words.completed,
                cell: (attended) => ended(attended.attempts),
              },
            ]}
            rows={everyone}
            rowKey={(attended) => attended.entry}
          />
        </details>
      </section>
      <section className="staff-section">
        <h2>{words.happenings}</h2>
        {happenings.length === 0 ? (
          <p>{words.nothingHappened}</p>
        ) : (
          <ol className="staff-report-happenings">
            {happenings.map((happening, place) => (
              <li key={`${happening.occurred_at} ${String(place)}`}>
                <time dateTime={happening.occurred_at}>
                  {time(happening.occurred_at)}
                </time>{" "}
                {words.happened(
                  // The end of admission refuses who waits or has not started.
                  happening.type === "entry.refused" &&
                    happening.actor === "assessment_platform"
                    ? "entry.unstarted"
                    : happening.type,
                  happening.entry === undefined
                    ? ""
                    : (names.get(happening.entry) ?? ""),
                  happening.incident?.text ??
                    happening.stated_reason ??
                    (happening.moved === undefined
                      ? undefined
                      : movedText(happening.moved)) ??
                    (happening.seconds === undefined
                      ? ""
                      : shownMinutes(
                          happening.seconds / MINUTE_SECONDS,
                          language,
                        )),
                )}
                {happening.type === "break.taken" ? (
                  <BreakEnd happening={happening} />
                ) : null}
              </li>
            ))}
          </ol>
        )}
      </section>
      <section className="staff-section">
        <h2>{words.signatures}</h2>
        {room === undefined ? null : <p>{words.ofRoomAlone}</p>}
        {signatures.length === 0 ? (
          <p>{words.unsigned}</p>
        ) : (
          <ul>
            {signatures.map((signature) => (
              <li key={`${signature.staff_member} ${signature.signed_at}`}>
                {words.signed(
                  signature.name,
                  time(signature.signed_at),
                  room === undefined ? signature.room : undefined,
                )}{" "}
                {signature.current ? words.holds : words.changedSince}
              </li>
            ))}
          </ul>
        )}
        <RefusalNotice
          refusal={signing.refusal}
          rules={{ precondition_failed: words.notSigned }}
          isAlone
        />
        {maySign ? (
          <Button variant="primary" onPress={sign}>
            {words.sign}
          </Button>
        ) : null}
      </section>
    </Page>
  );
}
