/**
 * The marks of a response that markers score, each with who gave it, and
 * the corrections of its scores, which leave the marks as they were
 * recorded (`specs/platform/marking` "Correcting a score").
 */
import type {
  Correction,
  Mark,
  MarksOfResponse,
  ValueRange,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ActorName } from "../../../api/actor-names.tsx";
import { Table } from "../../../components/index.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { shownTime } from "../../../time/shown.ts";
import { inItsRange } from "./values.tsx";

type Words = ExaminationsStrings["results"];

/** The outcomes markers give values to, as the marks `given` hold them. */
export function markedOutcomes(given: MarksOfResponse): readonly string[] {
  return Object.keys(given.marks[0]?.values ?? {});
}

/** What the item says each outcome means that markers give, by identifier. */
export type MarkedLabels = Readonly<Record<string, string>>;

/** The points `value` with those they are of, as `range` says. */
export function pointsOf(
  value: number,
  range: ValueRange | undefined,
  language: Language,
  words: Words,
): string {
  const { minimum, maximum } = range ?? {};
  return inItsRange(
    new Intl.NumberFormat(language).format(value),
    {
      ...(minimum === undefined || minimum === 0 ? {} : { minimum }),
      ...(maximum === undefined ? {} : { maximum }),
    },
    language,
    words,
  );
}

/** What `range` lets a question be marked. */
export function rangeText(
  { minimum, maximum }: ValueRange,
  language: Language,
  { markedIn }: Words,
): string {
  const number = new Intl.NumberFormat(language);
  return maximum === undefined
    ? minimum === undefined
      ? markedIn.any
      : markedIn.atLeast(number.format(minimum))
    : minimum === undefined || minimum === 0
      ? markedIn.outOf(number.format(maximum))
      : markedIn.between(number.format(minimum), number.format(maximum));
}

/** The marks of `mark` in one line, each with its name where they are several. */
export function markText(
  { values, ranges }: Pick<Mark, "ranges" | "values">,
  labels: MarkedLabels,
  language: Language,
  words: Words,
): string {
  const marks = Object.entries(values);
  return marks
    .map(([outcome, value]) => {
      const points = pointsOf(value, ranges[outcome], language, words);
      return marks.length === 1
        ? points
        : `${points} (${labels[outcome] ?? outcome})`;
    })
    .join(" + ");
}

/** Why `given`, a mark or a correction, does not count, if so. */
export function whyUncounted(
  given: Pick<Mark, "other_ranges" | "ranges" | "replaced_at">,
  labels: MarkedLabels,
  language: Language,
  words: Words,
): string | undefined {
  if (given.replaced_at !== undefined) {
    return words.changedByMarker;
  }
  if (given.other_ranges === undefined) {
    return undefined;
  }
  const since = Object.entries(given.other_ranges);
  return since
    .flatMap(([outcome, range]) => {
      const before = given.ranges[outcome] ?? {};
      if (
        before.minimum === range.minimum &&
        before.maximum === range.maximum
      ) {
        return [];
      }
      const reason = words.givenInOtherRange(
        rangeText(before, language, words),
        rangeText(range, language, words),
      );
      return since.length === 1
        ? [reason]
        : [`${labels[outcome] ?? outcome}: ${reason}`];
    })
    .join(" ");
}

/** The marks and the corrections `given` of the response to `question`. */
export function Marks({
  question,
  given,
  labels,
  names,
  heading: Heading,
}: {
  /** What the question is called, which names the tables. */
  readonly question: string;
  readonly given: MarksOfResponse;
  readonly labels: MarkedLabels;
  /** The names of those who act, by identifier, as far as they are known. */
  readonly names: ReadonlyMap<string, string>;
  /** The level of the headings, one below that of what holds them. */
  readonly heading: "h2" | "h3";
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const outcomes = markedOutcomes(given);
  const why = (one: Mark | Correction) =>
    whyUncounted(one, labels, language, words);
  // Only where one does not count, which is rare.
  const uncountedIn = (each: readonly (Mark | Correction)[]) =>
    each.every((one) => why(one) === undefined)
      ? []
      : [
          {
            id: "uncounted",
            name: words.doesNotCount,
            cell: (one: Mark | Correction) => why(one) ?? "",
          },
        ];
  return (
    <>
      <Heading>{words.marks}</Heading>
      {given.marks.length === 0 ? (
        <p>{words.noMarks}</p>
      ) : (
        <Table<Mark>
          label={words.marksOf(question)}
          columns={[
            {
              id: "marked_by",
              name: words.marker,
              isRowHeader: true,
              cell: ({ marked_by }) => (
                <ActorName actor={marked_by} names={names} />
              ),
            },
            ...outcomes.map((outcome) => ({
              id: `outcome-${outcome}`,
              name:
                outcomes.length === 1
                  ? words.mark
                  : (labels[outcome] ?? outcome),
              cell: ({ values, ranges }: Mark) => {
                const value = values[outcome];
                return value === undefined
                  ? ""
                  : pointsOf(value, ranges[outcome], language, words);
              },
            })),
            {
              id: "comment",
              name: words.markComment,
              cell: ({ comment }) => (
                <span className="staff-written">{comment}</span>
              ),
            },
            {
              id: "marked_at",
              name: words.markedAt,
              cell: (mark) => shownTime(mark.marked_at, language),
            },
            ...uncountedIn(given.marks),
          ]}
          rows={given.marks}
          rowKey={({ id }) => id}
        />
      )}
      {given.corrections.length === 0 ? null : (
        <>
          <Heading>{words.corrections}</Heading>
          <Table<Correction>
            label={words.correctionsOf(question)}
            columns={[
              {
                id: "corrected_by",
                name: words.correctedBy,
                isRowHeader: true,
                cell: (correction) => (
                  <ActorName actor={correction.corrected_by} names={names} />
                ),
              },
              ...(outcomes.length === 1
                ? []
                : [
                    {
                      id: "outcome",
                      name: words.correctedOutcome,
                      cell: ({ outcome }: Correction) =>
                        labels[outcome] ?? outcome,
                    },
                  ]),
              {
                id: "value",
                name: words.correctedValue,
                cell: ({ outcome, value, ranges }) =>
                  pointsOf(value, ranges[outcome], language, words),
              },
              {
                id: "reason",
                name: words.reason,
                cell: ({ reason }) => (
                  <span className="staff-written">{reason}</span>
                ),
              },
              {
                id: "corrected_at",
                name: words.correctedAt,
                cell: (correction) =>
                  shownTime(correction.corrected_at, language),
              },
              ...uncountedIn(given.corrections),
            ]}
            rows={given.corrections}
            rowKey={({ id }) => id}
          />
        </>
      )}
    </>
  );
}
