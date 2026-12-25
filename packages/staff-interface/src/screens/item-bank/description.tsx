/**
 * The scores of a version of a content object, in the words of an author, and
 * what of it Provatia cannot run or never sets.
 */
import type { ContentDescription } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice, Table } from "../../components/index.ts";
import { itemBankStrings } from "../../locales/item-bank/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";

/** An outcome of a description. */
type Outcome = ContentDescription["outcomes"][number];

/**
 * The rules of the version that never give their variable a value, for an
 * author to mend; nothing when it has none.
 */
export function MisfitRules({
  rules,
}: {
  readonly rules: ContentDescription["misfit_rules"];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  if (rules.length === 0) {
    return null;
  }
  return (
    <Notice>
      <p>{words.misfitRules}</p>
      <ul className="staff-list">
        {rules.map((rule) => (
          <li key={`${String(rule.line)}:${String(rule.column)}`}>
            {words.misfitRule(
              rule.variable,
              rule.declared,
              rule.given,
              strings.diagnostics.place(rule.line, rule.column),
            )}
          </li>
        ))}
      </ul>
    </Notice>
  );
}

/**
 * Says of a version that holds what QTI leaves to a vendor what follows from
 * it, and where each stands in the document; nothing of another version.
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
        {extensions.map(({ kind, line, column }) => (
          <li key={`${String(line)}:${String(column)}`}>
            {names[kind] ?? kind} {strings.diagnostics.place(line, column)}
          </li>
        ))}
      </ul>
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
