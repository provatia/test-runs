/**
 * Values of the JSON binding of QTI values as a person reads them: the
 * outcomes of a result and the responses a candidate gave. The kernel's API
 * guide describes the binding (`docs/kernel-api/conventions.md`).
 */
import type { QtiValue, TestOutcome } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { FileButton } from "../../../forms/file-button.tsx";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { UnscannedFiles } from "../unscanned-files.tsx";

/** Values by the identifier of the variable that holds each. */
type Values = Readonly<Record<string, QtiValue>>;

/** A file among a response's values. */
interface HeldFile {
  readonly id: string;
  readonly name: string;
}

/** `value` as an object, empty when it is none. */
function members(value: unknown): Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null
    ? (value as Readonly<Record<string, unknown>>)
    : {};
}

/** The text of the single value `held`; a pair and a point hold two parts. */
function textOf(held: unknown): string {
  return typeof held === "string"
    ? held
    : Array.isArray(held)
      ? held.map(textOf).join(" ")
      : JSON.stringify(held);
}

/** The single values `value` holds, none for NULL, each without its type. */
function singlesOf(value: QtiValue): readonly unknown[] {
  if ("record" in value) {
    return (value.record ?? []).map(
      ({ name, base }) => `${name}: ${singlesOf({ base }).map(textOf).join()}`,
    );
  }
  return "base" in value
    ? Object.values(value.base ?? {})
    : Object.values(value.list ?? {}).flat();
}

/**
 * The score `shown` with what its outcome declares: its maximum, or on a scale
 * that does not begin at 0 both its ends, and the least score that passes.
 */
export function inItsRange(
  shown: string,
  {
    minimum,
    maximum,
    pass_score: least,
  }: Pick<TestOutcome, "maximum" | "minimum" | "pass_score">,
  language: Language,
  words: Pick<
    ExaminationsStrings["results"],
    "scoreOf" | "scoreOnScale" | "scoreToPass"
  >,
): string {
  const number = new Intl.NumberFormat(language);
  const measured =
    maximum === undefined
      ? shown
      : minimum === undefined
        ? words.scoreOf(shown, number.format(maximum))
        : words.scoreOnScale(
            shown,
            number.format(minimum),
            number.format(maximum),
          );
  return least === undefined
    ? measured
    : words.scoreToPass(measured, number.format(least));
}

/**
 * `held` as `language` writes it, with each of its decimals, of which a score
 * is shown 3 at most. The last of the 17 digits that a sum of decimals may
 * leave are not its own; those of a whole number are.
 */
function inFull(held: number, language: Language): string {
  return new Intl.NumberFormat(language, {
    maximumFractionDigits: 20,
  }).format(Number.isInteger(held) ? held : Number(held.toPrecision(15)));
}

/** The words for a truth value. */
type Truth = Pick<ExaminationsStrings["results"], "no" | "yes">;

/** The single value `held`, with a number as `written` gives it. */
function shownSingle(
  held: unknown,
  written: (held: number) => string,
  words: Truth,
): string {
  return typeof held === "number"
    ? written(held)
    : typeof held === "boolean"
      ? words[held ? "yes" : "no"]
      : textOf(held);
}

/** The values of the score `value` in one line, or `undefined` for NULL. */
export function shownValue(
  value: QtiValue | undefined,
  language: Language,
  words: Truth,
): string | undefined {
  const singles = value === undefined ? [] : singlesOf(value);
  const number = new Intl.NumberFormat(language);
  return singles.length === 0
    ? undefined
    : singles
        .map((held) => shownSingle(held, (one) => number.format(one), words))
        .join(", ");
}

/**
 * The text or the number that `value` holds as it was typed, or `undefined`
 * for any other value.
 */
export function shownText(
  value: QtiValue | undefined,
  language: Language,
): string | undefined {
  const base = value !== undefined && "base" in value ? value.base : undefined;
  const typed = members(base);
  const held = typed["string"] ?? typed["integer"] ?? typed["float"];
  return typeof held === "number"
    ? inFull(held, language)
    : typeof held === "string"
      ? held
      : undefined;
}

/** The number that `value` holds, or `undefined` for any other value. */
export function numberIn(value: QtiValue | undefined): number | undefined {
  const [held] = value === undefined ? [] : singlesOf(value);
  return typeof held === "number" ? held : undefined;
}

/** Whether the single value `held` is a file the kernel holds. */
function isFile(held: unknown): held is HeldFile {
  const { id, name } = members(held);
  return typeof id === "string" && typeof name === "string";
}

/** The single value `held` of the attempt `attempt`. */
function Single({
  attempt,
  held,
}: {
  readonly attempt: string;
  readonly held: unknown;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  return isFile(held) ? (
    <FileButton
      label={words.saveFile(held.name)}
      path={`/v1/attempts/${attempt}/files/${held.id}`}
      name={held.name}
    />
  ) : (
    <span className="staff-written">
      {shownSingle(held, (number) => inFull(number, language), words)}
    </span>
  );
}

/** Each of `values`, of the attempt `attempt`, after its identifier. */
export function ValueList({
  attempt,
  values,
}: {
  readonly attempt: string;
  readonly values: Values;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const entries = Object.entries(values);
  const holdsFile = entries.some(([, value]) => singlesOf(value).some(isFile));
  return entries.length === 0 ? (
    areaStrings.results.noValue
  ) : (
    <>
      {holdsFile ? <UnscannedFiles /> : null}
      <ul className="staff-list">
        {entries.map(([identifier, value]) => {
          const singles = singlesOf(value);
          return (
            <li key={identifier}>
              <code>{identifier}</code>{" "}
              {singles.length === 0 ? (
                <span>{areaStrings.results.noValue}</span>
              ) : singles.length === 1 ? (
                <Single attempt={attempt} held={singles[0]} />
              ) : (
                <ul className="staff-values">
                  {singles.map((held, index) => (
                    <li key={index}>
                      <Single attempt={attempt} held={held} />
                    </li>
                  ))}
                </ul>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}
