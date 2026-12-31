/**
 * The questions of a result: each it was given as a row under the number the
 * candidate saw, one never opened too, with the answer, the right one, and
 * the points before the test weighs them. A row opens to the question as the
 * candidate saw it, and to what traces a score that is in doubt.
 */
import { numberOf } from "@provatia/kernel-client";
import type {
  AnsweredItem,
  ItemOfResult,
  ResultOfOneAttempt,
  Scope,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { ReadInPlace } from "../../../api/reads.tsx";
import { FileButton } from "../../../forms/file-button.tsx";
import { filesOf, ItemShown } from "../../../item/item-shown.tsx";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { MINUTE_SECONDS } from "../../../time/units.ts";
import { questionName } from "../question.ts";
import { UnscannedFiles } from "../unscanned-files.tsx";
import { Marks } from "./marks.tsx";
import { shownText, ValueList } from "./values.tsx";

/** `seconds` as minutes and seconds in `language`. */
function shownDuration(seconds: number, language: string): string {
  const whole = Math.round(seconds);
  const part = (value: number, unit: "minute" | "second") =>
    new Intl.NumberFormat(language, { style: "unit", unit }).format(value);
  return [
    ...(whole < MINUTE_SECONDS
      ? []
      : [part(Math.floor(whole / MINUTE_SECONDS), "minute")]),
    part(whole % MINUTE_SECONDS, "second"),
  ].join(" ");
}

/**
 * What `item` earned: all of its points where it is annulled, and 0 where it
 * was never opened, as the test counts them.
 */
function pointsOf({
  outcomes,
  opened,
  annulled,
  maximum,
}: ItemOfResult): number | undefined {
  const { SCORE: score } = outcomes;
  return annulled ? maximum : opened ? score && numberOf(score) : 0;
}

/**
 * The answer given to `item`, empty where there is none, and the right one, as
 * a person writes them.
 */
function answersOf(
  { chosen_labels, correct_labels, responses, correct_responses }: ItemOfResult,
  language: Language,
): {
  readonly given?: string;
  readonly right?: string;
  /** Whether several options are right. */
  readonly areSeveral?: boolean;
} {
  if (correct_labels !== undefined) {
    const list = new Intl.ListFormat(language);
    // An option without a letter is named by its words, which may be many.
    const named = (labels: readonly string[]) =>
      list.format(
        labels.map((label) => (/\s/u.test(label) ? `“${label}”` : label)),
      );
    return {
      given: named(chosen_labels ?? []),
      right: named(correct_labels),
      areSeveral: correct_labels.length > 1,
    };
  }
  // What was typed is read as it is; the identifiers of what was dragged or
  // drawn say nothing to a person.
  const [[identifier, right] = [], ...others] = Object.entries(
    correct_responses ?? {},
  );
  const text = right && shownText(right, language);
  const isUnanswered = Object.values(responses ?? {})
    .flatMap((response): unknown[] => Object.values(response))
    .every((value) => value === null);
  return identifier === undefined || text === undefined || others.length > 0
    ? responses !== undefined && isUnanswered
      ? { given: "" }
      : {}
    : {
        given: shownText(responses?.[identifier], language) ?? "",
        right: text,
      };
}

/** What a row says of `item`: how it was answered, and what it earned. */
function said(
  item: ItemOfResult,
  language: Language,
  { results: words }: ExaminationsStrings,
): string {
  const { opened, correct, marks, maximum, number, not_rescored, outcomes } =
    item;
  const shown = new Intl.NumberFormat(language);
  const { given, right, areSeveral } = answersOf(item, language);
  const answer = item.annulled
    ? words.annulled
    : opened
      ? correct === undefined
        ? undefined
        : words.answered(correct, given, right, areSeveral)
      : words.neverOpened;
  const points = pointsOf(item);
  const earned =
    marks !== undefined && marks.state !== "settled"
      ? marks.state === "settling"
        ? words.settling
        : words.statuses.awaiting_marking
      : opened && outcomes["SCORE"] === undefined && maximum !== undefined
        ? words.awaited
        : points === undefined || number === undefined
          ? undefined
          : maximum === undefined
            ? words.points(points)
            : words.scoreOf(shown.format(points), shown.format(maximum));
  const kept = not_rescored && words.isNotRescored;
  return [answer, [earned, kept].filter(Boolean).join(", ")]
    .filter(Boolean)
    .join(" ");
}

/** What the score of `item` is traced by: its variables and its time. */
function Trace({
  attempt,
  item: { key, outcomes, responses, duration },
}: {
  readonly attempt: string;
  readonly item: ItemOfResult;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  return (
    <details className="staff-details">
      <summary>{words.trace}</summary>
      <dl className="staff-facts">
        <dt>{words.key}</dt>
        <dd>
          <code>{key}</code>
        </dd>
        {responses === undefined ? null : (
          <>
            <dt>{words.responses}</dt>
            <dd>
              <ValueList attempt={attempt} values={responses} />
            </dd>
          </>
        )}
        <dt>{words.outcomes}</dt>
        <dd>
          <ValueList attempt={attempt} values={outcomes} />
        </dd>
        <dt>{words.duration}</dt>
        <dd>{shownDuration(duration, language)}</dd>
      </dl>
    </details>
  );
}

/** The question `item` as the candidate saw it, with what they answered. */
function Asked({
  attempt,
  item: { key, correct, correct_labels: labels, correct_responses: right },
}: {
  readonly attempt: string;
  readonly item: ItemOfResult;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const {
    value: answered,
    refusal,
    retry,
  } = useLoaded<AnsweredItem>(
    `/v1/attempts/${attempt}/result/items/${encodeURIComponent(key)}`,
    // It is said where the question would stand.
    { isAside: true },
  );
  if (answered === undefined) {
    return (
      <ReadInPlace
        isAwaited={refusal === undefined}
        refusal={refusal}
        onRetry={retry}
      />
    );
  }
  const files = filesOf(answered.responses);
  return (
    <>
      <ItemShown answered={answered} files={`/v1/attempts/${attempt}/files`} />
      {files.length === 0 ? null : <UnscannedFiles />}
      {files.map(({ id, name = id }) => (
        <FileButton
          key={id}
          label={words.saveFile(name)}
          path={`/v1/attempts/${attempt}/files/${id}`}
          name={name}
        />
      ))}
      {correct !== false || labels !== undefined || !right ? null : (
        <>
          <h3>{words.rightAnswer}</h3>
          <ItemShown answered={{ ...answered, responses: right }} isSolution />
        </>
      )}
    </>
  );
}

/** The question `item` of `result`, called `name`, once it is open. */
function Opened({
  result,
  item,
  name,
  scopes,
  names,
}: {
  readonly result: ResultOfOneAttempt;
  readonly item: ItemOfResult;
  readonly name: string;
  readonly scopes: readonly Scope[];
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const { attempt, examination } = result;
  const { comment, marks, marked_labels: labels = {}, title } = item;
  const { not_rescored: notRescored } = item;
  const mayChange = scopes.includes("results:write");
  return (
    <>
      {notRescored === undefined ? null : (
        <p>{words.notRescored[notRescored.reason](notRescored.version)}</p>
      )}
      {notRescored === undefined || !mayChange ? null : (
        <>
          <p>{words.notRescoredRemedies[notRescored.reason]}</p>
          <div className="staff-actions">
            <ActionLink to={`/item-bank/${item.item}`}>
              {words.rescoreAgain(name)}
            </ActionLink>
          </div>
        </>
      )}
      {title === undefined ? null : <Asked attempt={attempt} item={item} />}
      {comment === undefined ? null : (
        <dl className="staff-facts">
          <dt>{words.comment}</dt>
          <dd className="staff-written">{comment}</dd>
        </dl>
      )}
      {marks === undefined ? null : (
        <Marks
          question={name}
          given={marks}
          labels={labels}
          names={names}
          heading="h3"
        />
      )}
      {marks?.state === "settled" && mayChange ? (
        <div className="staff-actions">
          <ActionLink
            to={`/examinations/${examination}/results/${attempt}/${marks.response}`}
          >
            {words.correctionOf(name)}
          </ActionLink>
        </div>
      ) : null}
      <Trace attempt={attempt} item={item} />
      {scopes.includes("content:read") ? (
        <p>
          <Link to={`/item-bank/${item.item}/versions/${String(item.version)}`}>
            {words.inItemBank(item.version)}
          </Link>
        </p>
      ) : null}
    </>
  );
}

/** The question `item` of `result`, a row that opens to it. */
function Question(shown: {
  readonly result: ResultOfOneAttempt;
  readonly item: ItemOfResult;
  readonly scopes: readonly Scope[];
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const { item } = shown;
  const areaStrings = examinationsStrings.useStrings();
  const language = useLanguage();
  // One request for each question looked at, and none for the others.
  const [isOpen, setIsOpen] = useState(false);
  const name = questionName(item, areaStrings) || item.key;
  const line = (
    <>
      {name} <span>{said(item, language, areaStrings)}</span>
    </>
  );
  return item.opened ? (
    <details
      className="staff-details staff-setting"
      onToggle={({ currentTarget }) => setIsOpen(currentTarget.open)}
    >
      <summary>{line}</summary>
      {isOpen ? <Opened {...shown} name={name} /> : null}
    </details>
  ) : (
    <p className="staff-setting staff-never-opened">{line}</p>
  );
}

/** The questions of `result`, for a staff member whose scopes are `scopes`. */
export function Questions({
  result,
  scopes,
  names,
}: {
  readonly result: ResultOfOneAttempt;
  readonly scopes: readonly Scope[];
  /** The names of those who act, by identifier, as far as they are known. */
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const { items } = result;
  const judged = items.filter(({ correct }) => correct !== undefined);
  // Those whose points the candidate lacks for it.
  const unopened = items.filter(({ opened, annulled }) => !opened && !annulled);
  const worth = unopened.reduce((sum, { maximum = 0 }) => sum + maximum, 0);
  return (
    <section className="staff-section">
      <h2>{words.items}</h2>
      <p>
        {[
          ...(items.length === unopened.length ? [words.noItems] : []),
          ...(judged.length === 0
            ? []
            : [
                words.rightCount(
                  judged.filter(({ correct }) => correct).length,
                  judged.length,
                ),
              ]),
          ...(unopened.length === 0
            ? []
            : [words.neverOpenedCount(unopened.length, worth)]),
          ...(items.some(({ title }) => title !== undefined)
            ? []
            : [words.answersAfterClose]),
        ].join(" ")}
      </p>
      <div>
        {items.map((item) => (
          <Question
            key={item.key}
            result={result}
            item={item}
            scopes={scopes}
            names={names}
          />
        ))}
      </div>
    </section>
  );
}
