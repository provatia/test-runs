/**
 * Everyone of an examination, for the invigilator who looks for one: each with
 * how far they are, found by the start of their name or number, and by where
 * they stand, a page at a time.
 */
import type {
  ObservationCounts,
  ObservedEntry,
} from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { usePages } from "../../../api/lists.ts";
import { Button, Row } from "../../../components/index.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { Listing } from "../../../lists/listing.tsx";
import { SearchField } from "../../../lists/search-field.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useKept } from "../../../navigation/kept.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownRemaining } from "../../../time/shown.ts";
import {
  type EntryStanding,
  isOnBreak,
  nameOf,
  OBSERVED_AFTER_MILLISECONDS,
  referenceOf,
  standingName,
} from "./observation.ts";

/** Where those stand who need nobody, as the strings name it. */
type Standing =
  "writing" | "onBreak" | "notStarted" | "absent" | "refused" | "completed";

/**
 * The standings, in the order a candidate goes through them, each as the
 * API names it.
 */
const STANDINGS: readonly (readonly [Standing, EntryStanding])[] = [
  ["writing", "writing"],
  ["onBreak", "on_break"],
  ["notStarted", "not_started"],
  ["absent", "absent"],
  ["refused", "refused"],
  ["completed", "completed"],
];

/**
 * From how many on the list has a search and filters. Chosen: fewer are read
 * at a glance, and these would only push them down.
 */
const GLANCE = 10;

/**
 * Everyone of the examination `id`, in `room` if given, whom `counts`
 * counts; `isBehind` where the screen says that nothing is read any more.
 */
export function Everyone({
  id,
  room,
  counts,
  isBehind = false,
}: {
  readonly id: string;
  readonly room: string | undefined;
  readonly counts: ObservationCounts;
  readonly isBehind?: boolean;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.invigilation;
  const language = useLanguage();
  const [shown, setShown] = useKept<EntryStanding | undefined>(
    "standing",
    undefined,
  );
  const [sought, setSought] = useKept("sought", "");
  const query = new URLSearchParams({
    ...(room === undefined ? {} : { room }),
    ...(shown === undefined ? {} : { standing: shown }),
    ...(sought === "" ? {} : { starts_with: sought }),
  }).toString();
  const pages = usePages<ObservedEntry>(
    `/v1/examinations/${id}/observation${query === "" ? "" : `?${query}`}`,
    { followedAfter: OBSERVED_AFTER_MILLISECONDS },
  );
  const everyone =
    counts.waiting +
    counts.suspended +
    counts.on_break +
    counts.writing +
    counts.not_started +
    counts.absent +
    counts.refused +
    counts.completed +
    counts.withdrawn;
  const row = useCallback(
    (entry: ObservedEntry) => {
      const { attempt } = entry;
      const left = attempt?.seconds_left;
      return (
        <Row
          title={
            <Link to={`/examinations/${id}/invigilation/${entry.id}`}>
              {nameOf(entry)}
            </Link>
          }
          value={
            attempt === undefined
              ? words.standings[standingName(entry)]
              : isOnBreak(entry)
                ? words.onBreak
                : attempt.state === "suspended"
                  ? sentenceCase(words.isPaused, language)
                  : left === undefined
                    ? words.writes
                    : shownRemaining(left)
          }
        >
          {referenceOf(entry)}
          {entry.room === null
            ? null
            : `, ${areaStrings.examinations.inRoom(entry.room)}`}
          {attempt === undefined
            ? null
            : `, ${words.answered(attempt.items_responded, attempt.items_presented)}`}
        </Row>
      );
    },
    [id, words, areaStrings, language],
  );
  return (
    <section className="staff-section">
      <h2>{words.everyone}</h2>
      {everyone < GLANCE ? null : (
        <>
          <SearchField
            label={strings.findPerson}
            sought={sought}
            onSearch={setSought}
          />
          <div className="staff-actions">
            {STANDINGS.filter(
              // Few examinations hold a candidate who may take a break, or
              // who was refused.
              ([, named]) =>
                (named !== "on_break" && named !== "refused") ||
                counts[named] > 0 ||
                shown === named,
            ).map(([each, named]) => (
              <Button
                key={each}
                isPressed={shown === named}
                onPress={() => setShown(shown === named ? undefined : named)}
              >
                {words.filters[each](counts[named])}
              </Button>
            ))}
          </div>
        </>
      )}
      <Listing
        label={words.everyone}
        pages={pages}
        rowKey={({ id }) => id}
        emptyText={sought === "" ? strings.nobody : strings.nobodyFound}
        isRefusalSaid={isBehind}
      >
        {row}
      </Listing>
    </section>
  );
}
