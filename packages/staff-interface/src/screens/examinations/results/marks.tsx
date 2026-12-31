/**
 * The marks of a response that markers score, each with who gave it, and
 * the corrections of its scores, which leave the marks as they were
 * recorded (`specs/platform/marking` "Correcting a score").
 */
import type {
  Correction,
  Mark,
  MarksOfResponse,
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

/** The outcomes markers give values to, as the marks `given` hold them. */
export function markedOutcomes(given: MarksOfResponse): readonly string[] {
  return Object.keys(given.marks[0]?.values ?? {});
}

/** What the item says each outcome means that markers give, by identifier. */
export type MarkedLabels = Readonly<Record<string, string>>;

/** The marks `values` in one line, each with its name where they are several. */
export function markText(
  values: Mark["values"],
  labels: MarkedLabels,
  language: Language,
): string {
  const number = new Intl.NumberFormat(language);
  const marks = Object.entries(values);
  return marks
    .map(([outcome, value]) =>
      marks.length === 1
        ? number.format(value)
        : `${number.format(value)} (${labels[outcome] ?? outcome})`,
    )
    .join(" + ");
}

/** Why `given`, a mark or a correction, does not count, if so. */
export function whyUncounted(
  given: Pick<Mark, "refused" | "replaced_at">,
  words: ExaminationsStrings["results"],
): string | undefined {
  return given.refused !== undefined
    ? words.outsideRange
    : given.replaced_at !== undefined
      ? words.changedByMarker
      : undefined;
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
  const number = new Intl.NumberFormat(language);
  const outcomes = markedOutcomes(given);
  // Only where one does not count, which is rare.
  const uncountedIn = (each: readonly (Mark | Correction)[]) =>
    each.every((one) => whyUncounted(one, words) === undefined)
      ? []
      : [
          {
            id: "uncounted",
            name: words.doesNotCount,
            cell: (one: Mark | Correction) => whyUncounted(one, words) ?? "",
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
              cell: ({ values }: Mark) => {
                const value = values[outcome];
                return value === undefined ? "" : number.format(value);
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
                cell: ({ value }) => number.format(value),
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
