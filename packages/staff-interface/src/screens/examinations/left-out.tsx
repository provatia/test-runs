/**
 * What candidates state of their own in one examination, such as additional
 * time, and the test of another does not take, and the additional time that it
 * does: told at the first press, before they are moved or entered there. What
 * was left out is told again once they are moved.
 */
import type {
  AddedEntries,
  ExaminationInFull,
  LeftOut,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../api/loading.ts";
import type { Operation } from "../../api/operation.ts";
import { Notice } from "../../components/index.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { shownMinutes } from "../../time/shown.ts";
import { MINUTE_SECONDS } from "../../time/units.ts";
import { partsOf } from "./named.ts";
import { calledOf } from "./needs.tsx";
import { offeredPath } from "./offered.ts";

/** The member of an entry that holds its additional time. */
const TIME = "additional_seconds";

/** The candidates about to go to another examination. */
export interface Going {
  readonly to: string;
  /** What that examination is called. */
  readonly title: string;
  readonly room: string | undefined;
  readonly records: readonly string[];
}

/** What was told of those who go. */
interface Told extends Going {
  /** How many state each value left out, by its place in an entry. */
  readonly leftOut: ReadonlyMap<string, number>;
  /** How many take each time along, by its place in an entry and its seconds. */
  readonly times: ReadonlyMap<string, ReadonlyMap<number, number>>;
}

/** Whether `told` was of the candidates `records` on their way to `to`. */
export function isOf(
  told: Told,
  { to, records }: Pick<Going, "to" | "records">,
): boolean {
  return told.to === to && told.records.join() === records.join();
}

/** `counts` with `more` more of `key`. */
function count<Key>(counts: Map<Key, number>, key: Key, more = 1): void {
  counts.set(key, (counts.get(key) ?? 0) + more);
}

/**
 * Asks, with `operation`, what of the examination `from` is left out, and which
 * additional times are taken along.
 */
export function useLeftOut(
  from: string,
  operation: Operation,
): {
  /** What was told last. */
  readonly told: Told | undefined;
  /**
   * Whether those of `going` may go: nothing of theirs is left out and no
   * time is taken along, or it was told at the press before.
   */
  readonly mayGo: (going: Going) => Promise<boolean>;
} {
  const [told, setTold] = useState<Told>();
  const mayGo = async (going: Going) => {
    if (told !== undefined && isOf(told, going)) {
      return true;
    }
    const leftOut = new Map<string, number>();
    const times = new Map<string, Map<number, number>>();
    for (const part of partsOf(going.records)) {
      const answer = await operation.send<AddedEntries>(
        "POST",
        `/v1/examinations/${going.to}/entries`,
        {
          body: {
            candidate_records: part,
            room: going.room,
            take_along_from: from,
            preview: true,
          },
        },
      );
      if (answer === undefined) {
        return false;
      }
      for (const { field, entries } of answer.value.left_out) {
        count(leftOut, field, entries);
      }
      for (const { additional_seconds: own = {} } of answer.value.added) {
        for (const [unit, seconds] of Object.entries(own)) {
          const field = `/${TIME}/${unit}`;
          const ofUnit = times.get(field) ?? new Map<number, number>();
          count(ofUnit, seconds);
          times.set(field, ofUnit);
        }
      }
    }
    if (leftOut.size + times.size === 0) {
      return true;
    }
    setTold({ ...going, leftOut, times });
    return false;
  };
  return { told, mayGo };
}

/**
 * What the test of the examination `from` calls each value left out, by its
 * place in an entry, one of `fields`.
 */
function useNames(
  from: ExaminationInFull | undefined,
  fields: readonly string[],
): (field: string) => string {
  const { leftOut: words, examinations } = examinationsStrings.useStrings();
  const isOfTime = fields.some((field) => field.split("/")[1] === TIME);
  const test = useLoaded<Test>(
    from !== undefined && isOfTime
      ? offeredPath(from.test, from.test_version)
      : undefined,
    { isAside: true },
  );
  const needs = from?.candidate_needs;
  return (field) => {
    const [, member, identifier = ""] = field.split("/");
    const isIt = (one: { readonly identifier: string }) =>
      one.identifier === identifier;
    if (member === TIME) {
      const unit = test.value?.timed_units.find(isIt);
      return words.time(calledOf(unit ?? { identifier }));
    }
    return needs?.parts.some(({ variable }) => variable === identifier) === true
      ? examinations.chosenParts
      : calledOf(needs?.scores.find(isIt) ?? { identifier });
  };
}

/**
 * What is left out of those who go, and the times taken along, as `told`, each
 * by the name that the test of the examination `from`, which they leave, gives
 * it.
 */
export function LeftOutNotice({
  told,
  from,
}: {
  readonly told: Told;
  readonly from: ExaminationInFull | undefined;
}): ReactNode {
  const words = examinationsStrings.useStrings().leftOut;
  const language = useLanguage();
  const { leftOut, times, title } = told;
  const nameOfValue = useNames(from, [...leftOut.keys(), ...times.keys()]);
  return (
    <Notice tone="error">
      <div>
        {leftOut.size === 0 ? null : (
          <>
            <p>{words.title(title)}</p>
            <ul className="staff-list">
              {[...leftOut].map(([field, entries]) => (
                <li key={field}>{words.of(nameOfValue(field), entries)}</li>
              ))}
            </ul>
          </>
        )}
        {times.size === 0 ? null : (
          <>
            <p>{words.brought(title)}</p>
            <ul className="staff-list">
              {[...times].flatMap(([field, ofUnit]) =>
                [...ofUnit].map(([seconds, entries]) => (
                  <li key={`${field} ${String(seconds)}`}>
                    {words.of(
                      words.timeOf(
                        nameOfValue(field),
                        shownMinutes(seconds / MINUTE_SECONDS, language),
                      ),
                      entries,
                    )}
                  </li>
                )),
              )}
            </ul>
          </>
        )}
        <p>{words.goOn}</p>
      </div>
    </Notice>
  );
}

/**
 * What those moved from the examination `from` to the one titled `title` left
 * behind, as the answers to their moves name it in `leftOut`. It counts
 * nobody, since the answer to a move sent again names nothing.
 */
export function LeftBehindNotice({
  leftOut,
  title,
  from,
}: {
  readonly leftOut: readonly LeftOut[];
  readonly title: string;
  readonly from: string;
}): ReactNode {
  const words = examinationsStrings.useStrings().leftOut;
  const fields = [...new Set(leftOut.map(({ field }) => field))];
  const left = useLoaded<ExaminationInFull>(
    fields.length === 0 ? undefined : `/v1/examinations/${from}`,
    { isAside: true },
  );
  const nameOfValue = useNames(left.value, fields);
  return fields.length === 0 ? null : (
    <Notice>
      <div>
        <p>{words.title(title)}</p>
        <ul className="staff-list">
          {fields.map((field) => (
            <li key={field}>{nameOfValue(field)}</li>
          ))}
        </ul>
      </div>
    </Notice>
  );
}
