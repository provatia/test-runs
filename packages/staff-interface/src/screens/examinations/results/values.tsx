/**
 * Values of the JSON binding of QTI values as a person reads them: the
 * outcomes of a result and the responses a candidate gave. The kernel's API
 * guide describes the binding (`docs/kernel-api/conventions.md`).
 */
import type { QtiValue } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { FileButton } from "../../../forms/file-button.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { UnscannedFiles } from "../../../shown/unscanned-files.tsx";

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
  const areaStrings = examinationsStrings.useStrings();
  const language = useLanguage();
  return isFile(held) ? (
    <FileButton
      label={areaStrings.results.saveFile(held.name)}
      path={`/v1/attempts/${attempt}/files/${held.id}`}
      name={held.name}
    />
  ) : (
    <span className="staff-written">
      {typeof held === "number"
        ? new Intl.NumberFormat(language).format(held)
        : textOf(held)}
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
