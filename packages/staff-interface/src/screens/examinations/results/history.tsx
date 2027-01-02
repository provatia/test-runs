/**
 * How a result came about, for whoever answers a candidate or their parents:
 * who gave each mark and who corrected it, who gave or changed a score from
 * outside the test, who annulled a question, who had it scored by another
 * version of a question or of the test, what computed scores again, and who
 * asked for a new scale of the cohort scores, who released the result, who ended
 * the attempt for misconduct or cleared the candidate of it, and who withdrew
 * them or reinstated them, the latest first.
 */
import type {
  ExaminationInFull,
  ResultOfOneAttempt,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ActorName } from "../../../api/actor-names.tsx";
import { Row, Rows } from "../../../components/index.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import type { Language, Strings } from "../../../locales/locale.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { ofWholeTest } from "../outcomes.ts";
import { questionName } from "../question.ts";
import { shownSpread } from "../standardised.ts";
import {
  type MarkedLabels,
  markedOutcomes,
  markText,
  pointsOf,
  whyUncounted,
} from "./marks.tsx";
import { numberIn, shownValue } from "./values.tsx";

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
  /** Each version that scores the result since, and where it is read. */
  readonly versions?: readonly { readonly said: string; readonly at: string }[];
  /** What it made of the scores, or what the attempt was of. */
  readonly changes?: readonly string[];
  /** Of several that reached the result at once: each, the latest first. */
  readonly together?: readonly Step[];
}

/** What each measure on the candidate is called by, but a reinstatement. */
const MEASURES: Readonly<
  Record<string, keyof ExaminationsStrings["incidents"]["types"]>
> = {
  "attempt.terminated": "terminated",
  "attempt.termination_lifted": "attempt.termination_lifted",
  "entry.withdrawn": "entry.withdrawn",
};

/** Puts the later of two steps first. */
function byTime(one: Step, other: Step): number {
  return Date.parse(other.at) - Date.parse(one.at);
}

type Revision = ResultOfOneAttempt["revisions"][number];

/** The strings of the examinations, with what scores without a label are called. */
type HistoryStrings = ExaminationsStrings & Pick<Strings, "scores">;

/** What the outcome `identifier`, which the test calls `label`, is called. */
function nameOf(
  identifier: string,
  label: string | undefined,
  scores: Strings["scores"],
): string {
  return label ?? ofWholeTest(identifier, scores) ?? identifier;
}

/** What `say` says of a score of the test that changed. */
function saidOf(
  { identifier, label, before, after }: Revision["changed"][number],
  say: HistoryStrings["results"]["scoreGiven"],
  { results: words, scores }: HistoryStrings,
  language: Language,
): string {
  return say(
    nameOf(identifier, label, scores),
    shownValue(before, language, words),
    shownValue(after, language, words),
  );
}

/**
 * The rescorings that made `revision`, each with the versions it put in place
 * and the pass marks these moved.
 */
function stepsOfRescorings(
  { number, revised_at: revisedAt, rescorings }: Revision,
  result: ResultOfOneAttempt,
  strings: HistoryStrings,
  language: Language,
): readonly Step[] {
  const { results: words } = strings;
  const least = (value: number | undefined) =>
    value === undefined
      ? undefined
      : new Intl.NumberFormat(language).format(value);
  return rescorings.map((rescoring, place) => ({
    id: `${String(number)} rescoring ${String(place)}`,
    at: rescoring.asked_at ?? revisedAt,
    title: words.revisions.rescored,
    actor: rescoring.asked_by,
    reason: rescoring.reason,
    versions: rescoring.versions.map(({ id, kind, title, ...put }) => {
      const question = result.items.find(({ item }) => item === id);
      const name =
        question === undefined ? "" : questionName(question, strings);
      return {
        said: words.versionInPlace(
          kind === "test"
            ? words.rescoredScoring
            : words.questionTitled(name || words.correctedQuestion, title),
          put.version,
          put.replaced_version,
        ),
        at: `/item-bank/${id}/versions/${String(put.version)}`,
      };
    }),
    changes: rescoring.pass_marks.map(({ identifier, label, before, after }) =>
      words.scoreBecame(
        words.passMarkOf(nameOf(identifier, label, strings.scores)),
        least(before),
        least(after),
      ),
    ),
  }));
}

/**
 * What `revision` was, none for one that a mark or a correction made, which
 * stands in the history itself and says who.
 */
function stepsOfRevision(
  revision: Revision,
  result: ResultOfOneAttempt,
  strings: HistoryStrings,
  language: Language,
): readonly Step[] {
  const { results: words } = strings;
  const { kind, given_by: actor, reason } = revision;
  if (kind === "mark" || kind === "correction") {
    return [];
  }
  const said = (changes: Revision["changed"], say: typeof words.scoreGiven) =>
    changes.map((change) => saidOf(change, say, strings, language));
  const given = said(revision.given, words.scoreGiven);
  const changed = said(revision.changed, words.scoreBecame);
  const annulled = revision.annulled.map((annulment): Step => {
    const question = result.items.find(({ item }) => item === annulment.item);
    return {
      id: `${String(revision.number)} ${annulment.item}`,
      at: annulment.annulled_at ?? revision.revised_at,
      title: words.annulledQuestion(
        question === undefined
          ? annulment.item
          : questionName(question, strings) || question.key,
      ),
      actor: annulment.annulled_by,
      reason: annulment.reason,
    };
  });
  // A result completed after an annulment has the points from its start.
  const causes =
    kind === "rescored"
      ? [...annulled, ...stepsOfRescorings(revision, result, strings, language)]
      : [];
  const [only, ...others] = causes;
  if (only !== undefined && others.length === 0) {
    return [{ ...only, changes: [...(only.changes ?? []), ...changed] }];
  }
  if (only !== undefined) {
    return [
      {
        id: String(revision.number),
        at: revision.revised_at,
        title: words.atOnce,
        together: causes.toSorted(byTime),
        changes:
          changed.length === 0 ? [] : [words.changed.together, ...changed],
      },
    ];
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

/**
 * The scales on which the cohort scores of `examination` were computed since
 * that of the first release, each with who asked for it and with what it
 * changed of the one before.
 */
function stepsOfScales(
  examination: ExaminationInFull | undefined,
  { outcomes }: ResultOfOneAttempt,
  { results: words, scores }: HistoryStrings,
  language: Language,
): readonly Step[] {
  const scales = examination?.cohort_scoring?.scales ?? [];
  return scales.slice(1).map((scale, place) => ({
    id: `scale ${scale.computed_at}`,
    at: scale.computed_at,
    title: words.cohort.newScale,
    actor: scale.asked_by,
    reason: scale.reason,
    changes: [
      words.cohort.countsSince,
      ...scale.compared.flatMap((compared, index) => {
        // Each scale holds the same scores, which the release has fixed.
        const former = scales[place]?.compared[index];
        const [before, after] = [former, compared].map((one) =>
          one === undefined ? "" : shownSpread(one, words.cohort, language),
        );
        const { target } = compared;
        const label = outcomes.find((one) => one.identifier === target)?.label;
        return before === after
          ? []
          : [words.scoreBecame(nameOf(target, label, scores), before, after)];
      }),
    ],
  }));
}

/**
 * The revision that each correction of `marks` made, by the identifier of the
 * correction: none of one that the result never took.
 */
function revisionsBy(
  marks: ResultOfOneAttempt["items"][number]["marks"],
  revisions: readonly Revision[],
): ReadonlyMap<string, Revision> {
  const made = new Map<string, Revision>();
  let left = revisions.filter(
    ({ kind, response }) =>
      kind === "correction" && response === marks?.response,
  );
  for (const { id, outcome, value } of marks?.corrections ?? []) {
    const revision = left.find(({ given }) =>
      given.some(
        ({ identifier, after }) =>
          identifier === outcome && numberIn(after) === value,
      ),
    );
    if (revision !== undefined) {
      made.set(id, revision);
      left = left.slice(left.indexOf(revision) + 1);
    }
  }
  return made;
}

/** The steps of `result`, of `examination`, the last one first. */
function stepsOf(
  result: ResultOfOneAttempt,
  examination: ExaminationInFull | undefined,
  strings: HistoryStrings,
  language: Language,
): readonly Step[] {
  const words = strings.results;
  const uncounted = (
    given: Parameters<typeof whyUncounted>[0],
    labels: MarkedLabels,
  ) => {
    const why = whyUncounted(given, labels, language, words);
    return why === undefined ? [] : [words.doesNotCount, why];
  };
  return [
    ...result.revisions.flatMap((revision) =>
      stepsOfRevision(revision, result, strings, language),
    ),
    ...stepsOfScales(examination, result, strings, language),
    ...result.items.flatMap((item) => {
      const question = questionName(item, strings);
      const { marks, marked_labels: labels = {} } = item;
      const made = revisionsBy(marks, result.revisions);
      const isOneOfSeveral =
        marks !== undefined && markedOutcomes(marks).length > 1;
      return [
        ...(marks?.marks ?? []).map((mark) => ({
          id: mark.id,
          at: mark.marked_at,
          title: words.markedAs(
            markText(mark, labels, language, words),
            question,
          ),
          actor: mark.marked_by,
          changes: uncounted(mark, labels),
        })),
        ...(marks?.corrections ?? []).map(({ outcome, ...correction }) => {
          const revision = made.get(correction.id);
          const replaced = revision?.given.find(
            ({ identifier }) => identifier === outcome,
          );
          return {
            id: correction.id,
            at: correction.corrected_at,
            title: words.correctedTo(
              pointsOf(
                correction.value,
                correction.ranges[outcome],
                language,
                words,
              ),
              [
                question,
                ...(isOneOfSeveral ? [labels[outcome] ?? outcome] : []),
              ]
                .filter((name) => name !== "")
                .join(": "),
              shownValue(replaced?.before, language, words),
            ),
            actor: correction.corrected_by,
            reason: correction.reason,
            changes: [
              ...(revision?.changed ?? []).map((change) =>
                saidOf(change, words.scoreBecame, strings, language),
              ),
              ...uncounted(correction, labels),
            ],
          };
        }),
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
    ...[...result.withdrawals, ...result.terminations].map(
      ({ type, occurred_at: at, actor, reason }) => ({
        id: `${type} ${at}`,
        at,
        title: strings.incidents.types[MEASURES[type] ?? "entry.reinstated"],
        actor,
        ...(reason === undefined ? {} : { reason }),
      }),
    ),
  ].toSorted(byTime);
}

/** What there is to say of `step` beside its title and its time. */
function Told({
  step,
  readsContent,
  names,
}: {
  readonly step: Step;
  /** Whether the reader may open a version of a question or of a test. */
  readonly readsContent: boolean;
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const language = useLanguage();
  const { actor, did, reason, versions = [], changes = [] } = step;
  const { together = [] } = step;
  return (
    <>
      {did === undefined ? null : `${did} `}
      {actor === undefined ? null : <ActorName actor={actor} names={names} />}
      {reason === undefined ? null : <p className="staff-written">{reason}</p>}
      {versions.map(({ said, at: to }) => (
        <p key={said}>{readsContent ? <Link to={to}>{said}</Link> : said}</p>
      ))}
      {together.length === 0 ? null : (
        <ul className="staff-notes">
          {together.map((cause) => (
            <li key={cause.id}>
              <p>
                {cause.title}, {shownMoment(cause.at, language)}
              </p>
              <Told step={cause} readsContent={readsContent} names={names} />
            </li>
          ))}
        </ul>
      )}
      {changes.map((change) => (
        <p key={change}>{change}</p>
      ))}
    </>
  );
}

/** The history of `result`, for a staff member whose scopes are `scopes`. */
export function History({
  result,
  examination,
  scopes,
  names,
}: {
  readonly result: ResultOfOneAttempt;
  /** The examination, once it is read. */
  readonly examination: ExaminationInFull | undefined;
  readonly scopes: readonly Scope[];
  /** The names of those who act, by identifier, as far as they are known. */
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const { scores } = useStrings();
  const strings = { ...examinationsStrings.useStrings(), scores };
  const words = strings.results;
  const language = useLanguage();
  const readsContent = scopes.includes("content:read");
  return (
    <section className="staff-section">
      <h2>{words.history}</h2>
      <Rows<Step>
        label={words.history}
        rows={stepsOf(result, examination, strings, language)}
        rowKey={({ id }) => id}
      >
        {(step) => {
          const { actor, versions = [], changes = [], together = [] } = step;
          const isBare =
            versions.length + changes.length + together.length === 0;
          return (
            <Row
              title={step.title}
              value={sentenceCase(shownMoment(step.at, language), language)}
            >
              {actor === undefined && isBare ? undefined : (
                <Told step={step} readsContent={readsContent} names={names} />
              )}
            </Row>
          );
        }}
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
