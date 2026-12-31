/**
 * How a result came about, for whoever answers a candidate or their parents:
 * who gave each mark and who corrected it, who gave or changed a score from
 * outside the test, who annulled a question, what computed scores again, who
 * released the result, and who withdrew the candidate or reinstated them, the
 * latest first.
 */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ActorName } from "../../../api/actor-names.tsx";
import { Row, Rows } from "../../../components/index.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { questionName } from "../question.ts";
import { markedOutcomes, markText, whyUncounted } from "./marks.tsx";
import { shownValue } from "./values.tsx";

/** Something that made the result what it is. */
interface Step {
  readonly id: string;
  readonly at: string;
  readonly title: string;
  /** Who did it, where somebody did. */
  readonly actor?: string | undefined;
  /** What they did, where the title says what came of it. */
  readonly did?: string;
  /** Why, as they wrote it. */
  readonly reason?: string | undefined;
  /** What it made of the scores, or what the attempt was of. */
  readonly changes?: readonly string[];
}

/** A revision of a result. */
type Revision = ResultOfOneAttempt["revisions"][number];

/**
 * What `revision` was, none for one that a mark or a correction made, which
 * stands in the history itself and says more.
 */
function stepsOfRevision(
  revision: Revision,
  result: ResultOfOneAttempt,
  strings: ExaminationsStrings,
  language: Language,
): readonly Step[] {
  const { results: words } = strings;
  const { kind, given_by: actor, reason } = revision;
  if (kind === "mark" || kind === "correction") {
    return [];
  }
  const said = (
    { identifier, label, before, after }: Revision["changed"][number],
    say: typeof words.scoreGiven,
  ) =>
    say(
      label ?? (identifier === "SCORE" ? words.total : identifier),
      shownValue(before, language, words),
      shownValue(after, language, words),
    );
  const given = revision.given.map((change) => said(change, words.scoreGiven));
  const changed = revision.changed.map((change) =>
    said(change, words.scoreBecame),
  );
  const annulled = revision.annulled.map((annulment, place) => {
    const question = result.items.find(({ item }) => item === annulment.item);
    return {
      id: `${String(revision.number)} ${annulment.item}`,
      at: annulment.annulled_at,
      title: words.annulledQuestion(
        question === undefined
          ? annulment.item
          : questionName(question, strings) || question.key,
      ),
      actor: annulment.annulled_by,
      reason: annulment.reason,
      // A result completed afterwards has the points from its start.
      changes: kind === "rescored" && place === 0 ? changed : [],
    };
  });
  if (kind === "rescored" && annulled.length > 0) {
    return annulled;
  }
  return [
    ...annulled,
    {
      id: String(revision.number),
      at: revision.revised_at,
      title:
        kind === "outcome_given" ? given.join(", ") : words.revisions[kind],
      actor,
      // The result takes a score entered before the attempt only at its end.
      ...(kind === "outcome_given" ? { did: words.enteredBy } : {}),
      reason,
      changes: [
        ...(kind === "completion"
          ? [words.withTest(result.test_title, result.test_version)]
          : []),
        ...(kind === "outcome_given" ? [] : given),
        ...changed,
      ],
    },
  ];
}

/** The steps of `result`, the last one first. */
function stepsOf(
  result: ResultOfOneAttempt,
  strings: ExaminationsStrings,
  language: Language,
): readonly Step[] {
  const words = strings.results;
  const uncounted = (given: Parameters<typeof whyUncounted>[0]) => {
    const why = whyUncounted(given, words);
    return why === undefined ? [] : [words.doesNotCount, why];
  };
  return [
    ...result.revisions.flatMap((revision) =>
      stepsOfRevision(revision, result, strings, language),
    ),
    ...result.items.flatMap((item) => {
      const question = questionName(item, strings);
      const { marks, marked_labels: labels = {} } = item;
      const isOneOfSeveral =
        marks !== undefined && markedOutcomes(marks).length > 1;
      return [
        ...(marks?.marks ?? []).map((mark) => ({
          id: mark.id,
          at: mark.marked_at,
          title: words.markedAs(
            markText(mark.values, labels, language),
            question,
          ),
          actor: mark.marked_by,
          changes: uncounted(mark),
        })),
        ...(marks?.corrections ?? []).map(({ outcome, ...correction }) => ({
          id: correction.id,
          at: correction.corrected_at,
          title: words.correctedTo(
            new Intl.NumberFormat(language).format(correction.value),
            [question, ...(isOneOfSeveral ? [labels[outcome] ?? outcome] : [])]
              .filter((name) => name !== "")
              .join(": "),
          ),
          actor: correction.corrected_by,
          reason: correction.reason,
          changes: uncounted(correction),
        })),
      ];
    }),
    ...(result.released_at === undefined
      ? []
      : [
          {
            id: "release",
            at: result.released_at,
            title: words.wasReleased,
            actor: result.released_by,
          },
        ]),
    ...result.withdrawals.map(({ type, occurred_at: at, actor, reason }) => ({
      id: `${type} ${at}`,
      at,
      title:
        strings.incidents.types[
          type === "entry.withdrawn" ? type : "entry.reinstated"
        ],
      actor,
      ...(reason === undefined ? {} : { reason }),
    })),
  ].toSorted((one, other) => Date.parse(other.at) - Date.parse(one.at));
}

/** The history of `result`, for a staff member whose scopes are `scopes`. */
export function History({
  result,
  scopes,
  names,
}: {
  readonly result: ResultOfOneAttempt;
  readonly scopes: readonly Scope[];
  /** The names of those who act, by identifier, as far as they are known. */
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const language = useLanguage();
  return (
    <section className="staff-section">
      <h2>{words.history}</h2>
      <Rows<Step>
        label={words.history}
        rows={stepsOf(result, areaStrings, language)}
        rowKey={({ id }) => id}
      >
        {({ at, title, actor, did, reason, changes = [] }) => (
          <Row
            title={title}
            value={sentenceCase(shownMoment(at, language), language)}
          >
            {actor === undefined && changes.length === 0 ? undefined : (
              <>
                {did === undefined ? null : `${did} `}
                {actor === undefined ? null : (
                  <ActorName actor={actor} names={names} />
                )}
                {reason === undefined ? null : (
                  <p className="staff-written">{reason}</p>
                )}
                {changes.map((change) => (
                  <p key={change}>{change}</p>
                ))}
              </>
            )}
          </Row>
        )}
      </Rows>
      {scopes.includes("invigilation:read") ? (
        <p>
          <Link
            to={`/examinations/${result.examination}/invigilation/${result.entry}`}
          >
            {words.whileWriting}
          </Link>
        </p>
      ) : null}
    </section>
  );
}
