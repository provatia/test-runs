/**
 * The scores of a version of a content object, in the words of an author, and
 * what of it will not work, or Provatia cannot run.
 */
import type { ContentDescription } from "@provatia/platform-client";
import { Fragment, type ReactNode } from "react";

import { Highlight, Notice, Table } from "../../components/index.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  itemBankStrings,
  type ItemBankStrings,
} from "../../locales/part-strings.ts";

type Outcome = ContentDescription["outcomes"][number];

/** What will not work in a version of a question, as the words name it. */
export function faultsOf({
  key_fault: fault,
  companion_materials: materials,
}: Pick<ContentDescription, "key_fault"> & {
  readonly companion_materials: readonly unknown[];
}) {
  return [
    ...(fault === undefined ? [] : [fault]),
    ...(materials.length === 0 ? [] : (["companion_materials"] as const)),
  ];
}

type WrongKey = ContentDescription["unmatched_keys"][number];

/**
 * What is wrong with `keys`, a reason after another, each with a line for
 * every key it holds of.
 */
function reasonsOf(
  keys: readonly WrongKey[],
  words: ItemBankStrings["itemBank"],
  placeOf: (line: number, column: number) => string,
): readonly (readonly [reason: string, lines: readonly string[]])[] {
  const isOfOptions = (value: string, options: readonly string[]) =>
    value.split(" ").every((end) => options.includes(end));
  const unknown: string[] = [];
  const unmade: string[] = [];
  const excess: string[] = [];
  for (const { values, options, most, line, column } of keys) {
    const place = placeOf(line, column);
    const pairs = values.filter((value) => isOfOptions(value, options));
    const others = values.filter((value) => !isOfOptions(value, options));
    if (others.length > 0) {
      unknown.push(
        words.unknownOptions(others.join(", "), options.join(", "), place),
      );
    }
    if (pairs.length > 0) {
      unmade.push(words.unmadePairs(pairs.join(", "), place));
    }
    if (most !== undefined) {
      excess.push(words.mostAnswers(most, place));
    }
  }
  const { wrongKeys } = words;
  return (
    [
      [wrongKeys.unknown, unknown],
      [wrongKeys.unmade, unmade],
      [wrongKeys.excess, excess],
    ] as const
  ).filter(([, lines]) => lines.length > 0);
}

/**
 * What is wrong with the key of the version, and what it brings that no
 * candidate gets, then `children`, how an author mends it; nothing when all
 * of it works.
 */
export function Faults({
  description,
  children,
}: {
  readonly description: ContentDescription;
  readonly children: ReactNode;
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const {
    key_fault: fault,
    unmatched_keys: keys,
    companion_materials: materials,
  } = description;
  if (faultsOf(description).length === 0) {
    return null;
  }
  const reasons = reasonsOf(keys, words, strings.diagnostics.place);
  const nobody =
    fault === "scores_nobody" ? (
      <Highlight>{words.faults.scores_nobody}.</Highlight>
    ) : null;
  return (
    <Notice>
      <div className="staff-section">
        {nobody === null || reasons.length > 0 ? null : <p>{nobody}</p>}
        {reasons.map(([reason, lines], index) => (
          <Fragment key={reason}>
            {index > 0 ? (
              <p>{reason}:</p>
            ) : nobody === null ? (
              <p>
                <Highlight>{reason}:</Highlight>
              </p>
            ) : (
              <p>
                {nobody} {reason}:
              </p>
            )}
            <ul className="staff-list">
              {lines.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </Fragment>
        ))}
        {materials.length === 0 ? null : (
          <>
            <p>{words.notGiven}</p>
            <ul className="staff-list">
              {materials.map(({ kind, title }, index) => (
                <li key={index}>
                  {title === undefined
                    ? words.materials[kind]
                    : words.materialNamed(words.materials[kind], title)}
                </li>
              ))}
            </ul>
          </>
        )}
        {children}
      </div>
    </Notice>
  );
}

/** How the key of a question that is changed here is corrected. */
export function KeyRemedy({
  description,
}: {
  readonly description: ContentDescription;
}): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  const isExcess = description.unmatched_keys.some(
    ({ most }) => most !== undefined,
  );
  return <p>{isExcess ? words.excessRemedy : words.keyRemedy}</p>;
}

/**
 * Says of a version that holds what QTI leaves to a vendor, itself or in a
 * question or a section document of it, what follows from it, and where each
 * stands; nothing of another version.
 */
export function NotRun({
  extensions,
}: {
  readonly extensions: ContentDescription["vendor_extensions"];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const names: Readonly<Record<string, string>> = words.extensions;
  return extensions.length === 0 ? null : (
    <Notice>
      <p>{words.cannotRun}</p>
      <ul className="staff-list">
        {extensions.map(({ kind, title, line, column }, index) => (
          <li key={index}>
            {words.extensionAt(
              names[kind] ?? kind,
              strings.diagnostics.place(line, column),
              title,
            )}
          </li>
        ))}
      </ul>
    </Notice>
  );
}

/**
 * What the tables of the outcomes hold that no score reaches, and the mappings
 * of the responses that no answer does, if anything.
 */
export function UnreachedEntries({
  description: { outcomes, hidden_entries: hidden = [] },
}: {
  readonly description: Pick<ContentDescription, "outcomes" | "hidden_entries">;
}): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  const tables = outcomes.flatMap(
    ({ identifier, unreached_entries: entries = [] }) =>
      entries.length === 0 ? [] : [{ identifier, entries }],
  );
  return tables.length + hidden.length === 0 ? null : (
    <Notice>
      {tables.map(({ identifier, entries }) => (
        <p key={identifier}>
          {words.unreachedEntries(identifier, entries.join(", "))}
        </p>
      ))}
      {hidden.map(({ variable, keys }) => (
        <p key={variable}>{words.hiddenEntries(variable, keys.join(", "))}</p>
      ))}
    </Notice>
  );
}

/** The scores of the version, if it has any. */
export function Scores({
  outcomes,
}: Pick<ContentDescription, "outcomes">): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const number = new Intl.NumberFormat(language);
  const bound = (value: number | undefined) =>
    value === undefined ? words.notDeclared : number.format(value);
  return outcomes.length === 0 ? null : (
    <details className="staff-details">
      <summary>{words.outcomes}</summary>
      <Table<Outcome>
        label={words.outcomes}
        columns={[
          {
            id: "identifier",
            name: words.outcome,
            isRowHeader: true,
            cell: (outcome) => <code>{outcome.identifier}</code>,
          },
          {
            id: "minimum",
            name: words.minimum,
            cell: (outcome) => bound(outcome.minimum),
          },
          {
            id: "maximum",
            name: words.maximum,
            cell: (outcome) => bound(outcome.maximum),
          },
          {
            id: "scorer",
            name: words.scoredBy,
            cell: (outcome) =>
              words.scorers[outcome.external_scored ?? "response_processing"],
          },
        ]}
        rows={outcomes}
        rowKey={(outcome) => outcome.identifier}
      />
    </details>
  );
}
