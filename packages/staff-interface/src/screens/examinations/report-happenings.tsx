/**
 * What happened in an examination, or in a room of it, as its report tells
 * it: a table in the order of time, each line with who did it, and what was
 * done or happened to several at once as one line with how many, which opens
 * to their names.
 */
import type { Report } from "@provatia/platform-client";
import { Fragment, type ReactNode } from "react";

import { ActorName } from "../../api/actor-names.tsx";
import { Table } from "../../components/index.ts";
import type { Language } from "../../locales/locale.ts";
import { useLanguage } from "../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { shownClock, shownMinutes, shownTime } from "../../time/shown.ts";
import { MINUTE_SECONDS } from "../../time/units.ts";
import { movedText, severalOf } from "./invigilation/entry-record.tsx";

type Occurrence = Report["happenings"][number];

/** What a line of the report shows: what one person did, to one or several. */
type Line = readonly [Occurrence, ...Occurrence[]];

/** The names of who did something, by their identifiers. */
type Names = ReadonlyMap<string, string>;

/**
 * What staff do to everyone of a room at once, what a close does, and what a
 * failure of the network does.
 */
const TO_SEVERAL: ReadonlySet<string> = new Set([
  "attempt.suspended",
  "attempt.resumed",
  "attempt.time_granted",
  "attempt.cut_off",
  "entry.unstarted",
  "examination.closed",
]);

/** What `happening` is called: the end of admission refuses nobody. */
export function kindOf({ type, actor }: Occurrence): string {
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
 * is one, as are those whose connection was gone from one minute to another,
 * what they did to one of them again begins another, and the close is told
 * with whom it found writing, if anybody.
 */
function linesOf(happenings: readonly Occurrence[]): readonly Line[] {
  const lines: [Occurrence, ...Occurrence[]][] = [];
  /** The last line of each act, with the entries it has. */
  const last = new Map<
    string,
    {
      readonly line: Occurrence[];
      readonly entries: Set<string | undefined>;
    }
  >();
  const isWritingClosed = happenings.some(
    ({ type, entry }) => type === "examination.closed" && entry !== undefined,
  );
  for (const happening of happenings) {
    const { type, entry, actor, unit, seconds, occurred_at: at } = happening;
    const { ended_at: end, ended_by: by } =
      type === "attempt.cut_off" ? happening : {};
    const isClose = type === "examination.closed";
    if (isClose && entry === undefined && isWritingClosed) {
      continue;
    }
    const kind = kindOf(happening);
    // One close ends every attempt, however long that takes.
    const act = [
      kind,
      ...(isClose
        ? []
        : [minuteOf(at), end && minuteOf(end), by, actor, unit, seconds]),
    ].join(" ");
    const before = TO_SEVERAL.has(kind) ? last.get(act) : undefined;
    if (before === undefined || before.entries.has(entry)) {
      const line: [Occurrence, ...Occurrence[]] = [happening];
      lines.push(line);
      last.set(act, { line, entries: new Set([entry]) });
    } else {
      before.line.push(happening);
      before.entries.add(entry);
    }
  }
  return lines;
}

/** What `happening` is told with besides whom it happened to. */
function detailOf(
  {
    type,
    incident,
    stated_reason: reason,
    moved,
    seconds,
    ended_at: end,
    ended_by: by,
  }: Occurrence,
  words: ExaminationsStrings["report"],
  language: Language,
): string {
  return (
    incident?.text ??
    reason ??
    (moved === undefined ? undefined : movedText(moved)) ??
    (type === "attempt.cut_off" && end !== undefined
      ? words.cutOffUntil(shownClock(end, language), by === "candidate")
      : undefined) ??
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
        {words.happened(kind, them, detailOf(first, words, language))}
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
