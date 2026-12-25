/**
 * The report of a closed examination, as its staff read, print, and sign
 * it: the attendance list, what happened in the order of time, and the
 * signatures, each saying whether the report still holds what was signed.
 */
import type { Examination, Report } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ActorName, useActorNames } from "../../api/actor-names.tsx";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Table } from "../../components/index.ts";
import {
  shownClock,
  shownDay,
  shownMinutes,
  shownTime,
} from "../../language/time.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { MINUTE_SECONDS } from "../../time-units.ts";
import { useToast } from "../../toast.tsx";
import { movedText } from "./invigilation/entry-record.tsx";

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

/** The report of the examination `id`, signed by who `maySign`. */
export function ReportScreen({
  id,
  maySign,
}: {
  readonly id: string;
  readonly maySign: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().report;
  const language = useLanguage();
  const path = `/v1/examinations/${id}/report`;
  // The report is read once the examination is closed, which it is of.
  const examination = useLoaded<Examination>(`/v1/examinations/${id}`);
  const state = examination.value?.state;
  const report = useLoaded<Report>(state === "closed" ? path : undefined);
  const signing = useOperation();
  const say = useToast();
  const parent = {
    to: `/examinations/${id}`,
    title: examination.value?.title ?? words.examination,
  };
  if (state !== undefined && state !== "closed") {
    return (
      <Page title={words.title} parent={parent}>
        <p>{words.notClosed}</p>
      </Page>
    );
  }
  if (report.value === undefined) {
    return (
      <UnreadPage
        title={words.title}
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
  const names = new Map(
    attendance.map((attended) => [
      attended.entry,
      attended.name ?? words.number(attended.number ?? 0),
    ]),
  );
  return (
    <Page
      title={words.title}
      heading={words.heading(title)}
      parent={{ to: `/examinations/${id}`, title }}
      actions={
        <Button
          variant="text"
          onPress={() => {
            print();
          }}
        >
          {words.print}
        </Button>
      }
    >
      <section className="staff-section">
        <h2>{words.attendance}</h2>
        <Table
          label={words.attendance}
          columns={[
            {
              id: "number",
              name: words.numberColumn,
              isRowHeader: true,
              cell: (attended) => String(attended.number ?? ""),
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
          rows={attendance}
          rowKey={(attended) => attended.entry}
        />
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
                  happening.type,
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
                          Math.round(happening.seconds / MINUTE_SECONDS),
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
        {signatures.length === 0 ? (
          <p>{words.unsigned}</p>
        ) : (
          <ul>
            {signatures.map((signature) => (
              <li key={`${signature.staff_member} ${signature.signed_at}`}>
                {words.signed(signature.name, time(signature.signed_at))}{" "}
                {signature.current ? words.holds : words.changedSince}
              </li>
            ))}
          </ul>
        )}
        <RefusalNotice refusal={signing.refusal} isAlone />
        {maySign ? (
          <Button
            variant="primary"
            onPress={() => {
              // The operation shows a refusal, and never rejects.
              void signing.send("POST", `${path}/signatures`).then((signed) => {
                if (signed !== undefined) {
                  say(words.isSigned);
                }
                report.reload();
              });
            }}
          >
            {words.sign}
          </Button>
        ) : null}
      </section>
    </Page>
  );
}
