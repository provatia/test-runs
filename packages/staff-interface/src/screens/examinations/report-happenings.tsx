/**
 * What happened in an examination, or in a room of it, as its report tells
 * it: a table in the order of time, each line with who did it, and what was
 * done to several at once as one line with how many, which opens to their
 * names.
 */
import type { Report } from "@provatia/platform-client";
import { Fragment, type ReactNode } from "react";

import { ActorName } from "../../api/actor-names.tsx";
import { Table } from "../../components/index.ts";
import type { Language } from "../../locales/locale.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { shownClock, shownMinutes, shownTime } from "../../time/shown.ts";
import { MINUTE_SECONDS } from "../../time/units.ts";
import { movedText, severalOf } from "./invigilation/entry-record.tsx";

type Occurrence = Report["happenings"][number];

/** What a line of the report shows: what one person did, to one or several. */
type Line = readonly [Occurrence, ...Occurrence[]];

/** The names of who did something, by their identifiers. */
type Names = ReadonlyMap<string, string>;

/** What staff do to everyone of a room at once, and what a close does. */
const TO_SEVERAL: ReadonlySet<string> = new Set([
  "attempt.suspended",
  "attempt.resumed",
  "attempt.time_granted",
  "entry.unstarted",
  "examination.closed",
]);

/** What `happening` is called: the end of admission refuses nobody. */
function kindOf({ type, actor }: Occurrence): string {
  return type === "entry.refused" && actor === "assessment_platform"
    ? "entry.unstarted"
    : type;
}

/** The minute of `instant`, as its lines show it. */
function minuteOf(instant: string): number {
  return Math.floor(Date.parse(instant) / (MINUTE_SECONDS * 1_000));
}

/**
 * The lines of `happenings`: what one person did to several within a minute
 * is one, and the close is told with whom it found writing, if anybody.
 */
function linesOf(happenings: readonly Occurrence[]): readonly Line[] {
  const lines = new Map<string, [Occurrence, ...Occurrence[]]>();
  const isWritingClosed = happenings.some(
    ({ type, entry }) => type === "examination.closed" && entry !== undefined,
  );
  for (const [place, happening] of happenings.entries()) {
    const { type, entry, actor, unit, seconds, occurred_at: at } = happening;
    const kind = kindOf(happening);
    if (type === "examination.closed" && entry === undefined) {
      if (!isWritingClosed) {
        lines.set(kind, [happening]);
      }
      continue;
    }
    const key = TO_SEVERAL.has(kind)
      ? [
          kind,
          // One close ends every attempt, however long that takes.
          ...(type === "examination.closed"
            ? []
            : [minuteOf(at), actor, unit, seconds]),
        ].join(" ")
      : String(place);
    const line = lines.get(key);
    if (line === undefined) {
      lines.set(key, [happening]);
    } else {
      line.push(happening);
    }
  }
  return [...lines.values()];
}

/** What `happening` is told with besides whom it happened to. */
function detailOf(
  { incident, stated_reason: reason, moved, seconds }: Occurrence,
  language: Language,
): string {
  return (
    incident?.text ??
    reason ??
    (moved === undefined ? undefined : movedText(moved)) ??
    (seconds === undefined
      ? ""
      : shownMinutes(seconds / MINUTE_SECONDS, language))
  );
}

/** When the break `happening` ended, and what ended it. */
function BreakEnd({
  happening: { ended_at: end, ended_by: by },
  actors,
}: {
  readonly happening: Occurrence;
  readonly actors: Names;
}): ReactNode {
  const words = examinationsStrings.useStrings().report.breakEnd;
  const language = useLanguage();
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
      <ActorName actor={by} names={actors} />.
    </>
  );
}

/** The `happenings` of a report, whose entries have the names `names`. */
export function Happenings({
  happenings,
  names,
  actors,
}: {
  readonly happenings: readonly Occurrence[];
  readonly names: Names;
  readonly actors: Names;
}): ReactNode {
  const {
    absences,
    incidents,
    report: words,
  } = examinationsStrings.useStrings();
  const language = useLanguage();
  if (happenings.length === 0) {
    return <p>{words.nothingHappened}</p>;
  }
  const nameOf = ({ entry }: Occurrence) =>
    entry === undefined ? [] : [names.get(entry) ?? ""];
  const what = (line: Line) => {
    const [first] = line;
    const kind = kindOf(first);
    const whom = line.flatMap(nameOf);
    const { incident } = first;
    const them =
      incident === undefined || first.entry !== undefined
        ? whom
        : [severalOf(incident, incidents)];
    return (
      <>
        {words.happened(kind, them, detailOf(first, language))}
        {kind === "break.taken" ? (
          <BreakEnd happening={first} actors={actors} />
        ) : null}
        {whom.length < 2 ? null : (
          <details className="staff-details">
            <summary>{absences.who}</summary>
            <p>
              {whom.map((name, index) => (
                <Fragment key={line[index]?.entry}>
                  {index === 0 ? null : ", "}
                  <span lang="">{name}</span>
                </Fragment>
              ))}
            </p>
          </details>
        )}
      </>
    );
  };
  return (
    <Table
      label={words.happenings}
      columns={[
        {
          id: "time",
          name: incidents.occurredAt,
          cell: ({ line: [first] }) =>
            shownTime(first.occurred_at, language, "minute"),
        },
        {
          id: "what",
          name: words.happenings,
          isRowHeader: true,
          cell: ({ line }) => what(line),
        },
        {
          id: "actor",
          name: words.actor,
          cell: ({ line: [first] }) =>
            first.actor === "candidate" ||
            kindOf(first) === "entry.unstarted" ? null : (
              <ActorName actor={first.actor} names={actors} />
            ),
        },
      ]}
      rows={linesOf(happenings).map((line, place) => ({ line, place }))}
      rowKey={({ place }) => String(place)}
    />
  );
}
