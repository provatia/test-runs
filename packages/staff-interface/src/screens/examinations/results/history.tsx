/**
 * How a result came about, for whoever answers a candidate or their parents:
 * who gave each mark, who corrected it, who released the result, and who
 * withdrew the candidate or reinstated them, in the order of time.
 */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ActorName } from "../../../api/actor-names.tsx";
import { Row, Rows } from "../../../components/index.ts";
import { shownMoment } from "../../../language/time.ts";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/examinations/strings.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { Link } from "../../../navigation/routing.tsx";
import { questionName } from "../question.ts";

/** Something that made the result what it is. */
interface Step {
  readonly id: string;
  readonly at: string;
  readonly title: string;
  /** Who did it, where somebody did. */
  readonly actor?: string | undefined;
  /** Why, as they wrote it. */
  readonly reason?: string;
}

/**
 * The steps of `result`, the first one first. The marks and the corrections
 * say more than the revisions they made, which stand for them alone to a
 * staff member whose scopes, `scopes`, do not read marks.
 */
function stepsOf(
  result: ResultOfOneAttempt,
  scopes: readonly Scope[],
  strings: ExaminationsStrings,
  language: Language,
): readonly Step[] {
  const words = strings.results;
  const number = new Intl.NumberFormat(language);
  const readsMarks = scopes.includes("marks:read");
  return [
    ...result.revisions
      .filter(
        ({ reason }) =>
          !readsMarks || reason === "completion" || reason === "rescored",
      )
      .map((revision) => ({
        id: String(revision.number),
        at: revision.revised_at,
        title: words.reasons[revision.reason],
      })),
    ...result.items.flatMap((item) => {
      const question = questionName(item, strings);
      return [
        ...(item.marks?.marks ?? []).map((mark) => ({
          id: mark.id,
          at: mark.recorded_at,
          title: words.markedAs(
            Object.values(mark.values)
              .map((value) => number.format(value))
              .join(" + "),
            question,
          ),
          actor: mark.marker,
        })),
        ...(item.marks?.corrections ?? []).map((correction) => ({
          id: correction.id,
          at: correction.corrected_at,
          title: words.correctedTo(number.format(correction.value), question),
          actor: correction.corrected_by,
          reason: correction.reason,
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
  ].toSorted((one, other) => Date.parse(one.at) - Date.parse(other.at));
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
    <details className="staff-details">
      <summary>{words.history}</summary>
      <Rows<Step>
        label={words.history}
        rows={stepsOf(result, scopes, areaStrings, language)}
        rowKey={({ id }) => id}
      >
        {({ at, title, actor, reason }) => (
          <Row title={title} value={shownMoment(at, language)}>
            {actor === undefined ? undefined : (
              <>
                <ActorName actor={actor} names={names} />
                {reason === undefined ? null : (
                  <p className="staff-written">{reason}</p>
                )}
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
    </details>
  );
}
