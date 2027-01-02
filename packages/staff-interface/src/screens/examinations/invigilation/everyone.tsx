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
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useKept } from "../../../navigation/kept.ts";
import { Link } from "../../../navigation/routing.tsx";
import {
  shownClock,
  shownMinutes,
  shownRemaining,
} from "../../../time/shown.ts";
import {
  cutOffSince,
  type EntryStanding,
  everyoneIn,
  isOnBreak,
  minutesWithoutEngine,
  nameOf,
  OBSERVED_AFTER_MILLISECONDS,
  referenceOf,
  standingName,
} from "./observation.ts";
import { usePausedWords } from "./paused.ts";

/** Where those stand whom a filter shows, as the strings name it. */
type Standing =
  | "writing"
  | "paused"
  | "onBreak"
  | "cutOff"
  | "notStarted"
  | "absent"
  | "refused"
  | "completed";

/** The standings, those with an open attempt first, as the API names each. */
const STANDINGS: readonly (readonly [Standing, EntryStanding])[] = [
  ["writing", "writing"],
  ["paused", "suspended"],
  ["onBreak", "on_break"],
  ["cutOff", "cut_off"],
  ["notStarted", "not_started"],
  ["absent", "absent"],
  ["refused", "refused"],
  ["completed", "completed"],
];

/** Where nobody stands in most examinations: named while somebody does. */
const RARE: ReadonlySet<EntryStanding> = new Set([
  "suspended",
  "on_break",
  "cut_off",
  "refused",
]);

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
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.invigilation;
  const language = useLanguage();
  const paused = usePausedWords();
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
  const row = useCallback(
    (entry: ObservedEntry) => {
      const { attempt } = entry;
      const left = attempt?.seconds_left;
      const withoutEngine = minutesWithoutEngine(entry);
      const unheardSince = cutOffSince(entry);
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
                  ? sentenceCase(paused(entry), language)
                  : unheardSince !== undefined
                    ? sentenceCase(
                        words.isCutOff(shownClock(unheardSince, language)),
                        language,
                      )
                    : withoutEngine !== undefined
                      ? sentenceCase(
                          words.awaitsEngine(
                            shownMinutes(withoutEngine, language),
                          ),
                          language,
                        )
                      : left === undefined
                        ? words.writes
                        : shownRemaining(left)
          }
        >
          {referenceOf(entry)}
          {entry.room === null ? null : `, ${entry.room}`}
          {attempt === undefined
            ? null
            : `, ${words.answered(attempt.items_responded, attempt.items_presented)}`}
        </Row>
      );
    },
    [id, words, paused, areaStrings, language],
  );
  return (
    <section className="staff-section">
      <h2>{words.everyone}</h2>
      {everyoneIn(counts) < GLANCE ? null : (
        <>
          <SearchField
            label={areaStrings.examinations.findPerson}
            sought={sought}
            onSearch={setSought}
          />
          <div className="staff-actions">
            {STANDINGS.filter(
              ([, named]) =>
                !RARE.has(named) || counts[named] > 0 || shown === named,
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
        emptyText={
          sought === ""
            ? areaStrings.examinations.nobody
            : areaStrings.examinations.nobodyFound
        }
        isRefusalSaid={isBehind}
      >
        {row}
      </Listing>
    </section>
  );
}
