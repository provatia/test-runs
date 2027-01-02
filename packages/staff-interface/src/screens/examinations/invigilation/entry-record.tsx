/**
 * The record of an entry: what happened to it, in order of time, each with
 * who did it, so that a disputed attempt can be reconstructed.
 */
import type {
  EntryRecord,
  Happening,
  Incident,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useMemo } from "react";

import { ActorName, useActorNames } from "../../../api/actor-names.tsx";
import { usePagedRows } from "../../../api/lists.ts";
import { type Loaded } from "../../../api/loading.ts";
import { Button, Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { shownClock, shownMinutes, shownTime } from "../../../time/shown.ts";
import { MINUTE_SECONDS } from "../../../time/units.ts";
import { useScores } from "../needs.tsx";

/** A happening, with its place in the record, which tells it from its like. */
type PlacedHappening = Happening & { readonly place: number };

/** The entry of `words` for `name`, or `name` itself without one. */
function wordsFor(
  words: Readonly<Record<string, string>>,
  name: string,
): string {
  return Object.hasOwn(words, name) ? (words[name] ?? name) : name;
}

/**
 * What `happening` was, in `words`: a pause that no colleague made is called
 * what it was.
 */
function titleOf(
  { type, reason, actor }: Happening,
  words: ExaminationsStrings["incidents"],
): string {
  if (reason === "break" && type === "suspended" && actor !== "candidate") {
    return words.pauses.break.givenBack;
  }
  return (reason === "break" || reason === "outage") &&
    (type === "suspended" || type === "resumed")
    ? words.pauses[reason][type]
    : wordsFor(words.types, type);
}

/** Where an entry was moved, and why, as whoever moved it wrote both. */
export function movedText({
  to_title: title,
  reason,
}: NonNullable<Happening["moved"]>): string {
  return `${title}: ${reason}`;
}

/** To whom `incident` happened, where it was not one candidate. */
export function severalOf(
  { room }: Pick<Incident, "room">,
  words: ExaminationsStrings["incidents"],
): string {
  return room ?? words.wholeExamination;
}

/** What was written down of `incident`. */
export function Written({
  incident: { text, severity, code },
}: {
  readonly incident: Pick<Incident, "text" | "severity" | "code">;
}): ReactNode {
  const words = examinationsStrings.useStrings().incidents;
  const number = new Intl.NumberFormat(useLanguage());
  return (
    <>
      <p className="staff-written">{text}</p>
      {severity === undefined ? null : (
        <p>{words.severityOf(number.format(severity))}</p>
      )}
      {code === undefined ? null : (
        <p>
          <code>{code}</code>
        </p>
      )}
    </>
  );
}

/** What the record tells of `happening` besides its type and who did it. */
function Details({
  happening,
  unitName,
}: {
  readonly happening: Happening;
  readonly unitName: (identifier: string) => string;
}): ReactNode {
  const { incidents, invigilation, marking } = examinationsStrings.useStrings();
  const language = useLanguage();
  const {
    incident,
    item,
    moved,
    number: place,
    stated_reason: why,
    last_heard_at: unheardSince,
    unit,
    seconds,
    former_seconds: former,
    outcome,
    score,
    taken_along_from: origin,
    type,
  } = happening;
  const { written } = useScores();
  const minutes = (length: number) =>
    shownMinutes(length / MINUTE_SECONDS, language);
  return (
    <>
      {place !== undefined ? (
        `, ${marking.question(place)}`
      ) : item === undefined ? null : (
        <>
          , <code>{item}</code>
        </>
      )}
      {unit === undefined ? null : (
        <>
          , <span lang="">{unitName(unit)}</span>
        </>
      )}
      {seconds !== undefined
        ? `, ${minutes(seconds)}`
        : type === "entry.additional_time_set"
          ? `, ${incidents.none}`
          : null}
      {former === undefined
        ? null
        : `, ${incidents.insteadOf(minutes(former))}`}
      {outcome === undefined ? null : (
        <>
          , <span lang="">{outcome}</span>, {written(score) || incidents.none}
        </>
      )}
      {origin === undefined ? null : `, ${incidents.takenAlongFrom(origin)}`}
      {unheardSince === undefined
        ? null
        : `, ${invigilation.isCutOff(shownClock(unheardSince, language))}`}
      {incident === undefined || incident.entry !== undefined
        ? null
        : `, ${severalOf(incident, incidents)}`}
      {moved === undefined ? null : (
        <p className="staff-written">{movedText(moved)}</p>
      )}
      {why === undefined ? null : <p className="staff-written">{why}</p>}
      {incident === undefined ? null : <Written incident={incident} />}
    </>
  );
}

/** The record `loaded`, the last thing that happened first. */
export function EntryRecordSection({
  loaded,
  unitName,
}: {
  readonly loaded: Loaded<EntryRecord>;
  /** What a unit of the test with that QTI identifier is called. */
  readonly unitName: (identifier: string) => string;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.incidents;
  const language = useLanguage();
  const names = useActorNames();
  const { value, refusal, reload } = loaded;
  const happenings = useMemo(
    () =>
      value?.happenings
        .map((happening, place): PlacedHappening => ({ ...happening, place }))
        .toReversed(),
    [value],
  );
  const pages = usePagedRows("record", happenings, { refusal, reload });
  const row = useCallback(
    (happening: PlacedHappening) => (
      <Row
        title={titleOf(happening, words)}
        value={
          <time dateTime={happening.occurred_at}>
            {shownTime(happening.occurred_at, language, "second")}
          </time>
        }
      >
        <ActorName actor={happening.actor} names={names} />
        <Details happening={happening} unitName={unitName} />
      </Row>
    ),
    [words, language, names, unitName],
  );
  return (
    <section className="staff-section">
      <div className="staff-head">
        <h2>{words.entryRecord}</h2>
        <Button variant="text" onPress={reload}>
          {areaStrings.examinations.refresh}
        </Button>
      </div>
      <Listing
        label={words.entryRecord}
        pages={pages}
        rowKey={({ place }) => String(place)}
        emptyText={words.nothing}
      >
        {row}
      </Listing>
    </section>
  );
}
