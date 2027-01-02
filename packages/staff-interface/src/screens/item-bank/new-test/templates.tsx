/**
 * The test templates, under what each is for, and the search that finds one by
 * its words (`specs/platform/staff-interface/tests` "Two ways to a new test").
 */
import type { TemplateSummary, TestTemplates } from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Row, Rows } from "../../../components/index.ts";
import { SearchField } from "../../../lists/search-field.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  itemBankStrings,
  newTestStrings,
} from "../../../locales/part-strings.ts";
import { useKept } from "../../../navigation/kept.ts";
import { Page } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";

/**
 * Whether `template` has each word of `sought` in its name or description, in
 * either language, or among the words it is found by besides.
 */
function has(
  { name, description, search_words: words }: TemplateSummary,
  sought: string,
): boolean {
  const text = [name.en, name.id, description.en, description.id, ...words]
    .join(" ")
    .toLowerCase();
  return sought
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word));
}

/** The templates of `group`, each a row that opens it. */
function TemplateRows({
  group,
  templates,
}: {
  readonly group: string;
  readonly templates: readonly TemplateSummary[];
}): ReactNode {
  const language = useLanguage();
  const row = useCallback(
    ({ id, name, description }: TemplateSummary) => (
      <Row
        title={<Link to={`/item-bank/templates/${id}`}>{name[language]}</Link>}
      >
        {description[language]}
      </Row>
    ),
    [language],
  );
  return (
    <Rows label={group} rows={templates} rowKey={({ id }) => id}>
      {row}
    </Rows>
  );
}

/**
 * Those of `templates` that a search for `sought` finds, by their groups, or
 * each of them where it finds none.
 */
function Found({
  templates,
  sought,
}: {
  readonly templates: readonly TemplateSummary[];
  readonly sought: string;
}): ReactNode {
  const { ways, templates: words } = newTestStrings.useStrings();
  const found =
    sought === ""
      ? templates
      : templates.filter((template) => has(template, sought));
  const shown = found.length === 0 ? templates : found;
  const groups = [...new Set(shown.map(({ group }) => group))];
  return (
    <>
      <p role="status">
        {sought === ""
          ? ""
          : found.length === 0
            ? words.noneFound
            : words.found(found.length)}
      </p>
      {found.length > 0 ? null : (
        <div>
          <ActionLink to="/item-bank/assembly">{ways.fromScratch}</ActionLink>
        </div>
      )}
      {groups.map((group) => {
        const of = shown.filter((template) => template.group === group);
        const rows = (
          <TemplateRows group={words.groups[group]} templates={of} />
        );
        return (
          <section key={group} className="staff-section">
            <h2>{words.groups[group]}</h2>
            {group === "school_subject" && shown === templates ? (
              // Nearly as many as the others, which would stand far below them.
              <details className="staff-details">
                <summary>{words.subjects(of.length)}</summary>
                {rows}
              </details>
            ) : (
              rows
            )}
          </section>
        );
      })}
    </>
  );
}

/** The screen on which an author chooses a template. */
export function Templates(): ReactNode {
  const { itemBank } = itemBankStrings.useStrings();
  const { templates: words } = newTestStrings.useStrings();
  const { value, refusal } = useLoaded<TestTemplates>("/v1/test-templates");
  const [sought, setSought] = useKept("sought", "");
  return (
    <Page
      title={words.title}
      parent={{ to: "/item-bank/new-test", title: itemBank.newTest }}
      lead={<p>{words.independence}</p>}
    >
      <RefusalNotice refusal={refusal} />
      {value === undefined ? null : (
        <>
          <SearchField
            label={words.find}
            sought={sought}
            onSearch={setSought}
          />
          <Found templates={value.templates} sought={sought} />
        </>
      )}
    </Page>
  );
}
