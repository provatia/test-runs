/**
 * Entering staff members from a list, and the file of the invitation links it
 * gave, which is saved at once and, until the screen is left, as often as it
 * is asked for (`specs/platform/staff-interface/settings` "File of invitation
 * links").
 */
import type { Answer, Role } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { renewActorNames } from "../../../api/actor-names.tsx";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Checkbox, Notice } from "../../../components/index.ts";
import { saveFile } from "../../../forms/file-button.tsx";
import {
  asSeparatedValues,
  ListEntry,
  ListSteps,
  type PreviewedList,
} from "../../../forms/list-entry.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  listEntryStrings,
  settingsStrings,
} from "../../../locales/part-strings.ts";
import { Page, type Parent } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import type { ListColumn } from "../../../spreadsheets/lists.ts";
import { readSeparatedValues } from "../../../spreadsheets/separated-values.ts";
import { writeWorkbook } from "../../../spreadsheets/workbook.ts";
import { shownMoment } from "../../../time/shown.ts";

/** The invitation links that an import gave. */
interface Links {
  /** The workbook that holds each with whose it is. */
  readonly content: Blob;
  /** How many staff members have one. */
  readonly count: number;
  /** When they expire, unless there is none. */
  readonly expiresAt: string | undefined;
}

/** The place of the link in a row of the API's answer, and of its expiry. */
const LINK = 5;
const EXPIRY = 6;

/** What an import gave: its links, or that there was none to give. */
function Imported({ links }: { readonly links: Links }): ReactNode {
  const { staffImport: words } = settingsStrings.useStrings();
  const language = useLanguage();
  return (
    <section className="staff-section">
      {links.expiresAt === undefined ? (
        <Notice>{words.noLinks}</Notice>
      ) : (
        <>
          <Notice>
            {words.links(links.count, shownMoment(links.expiresAt, language))}
          </Notice>
          <p>{words.handOut}</p>
        </>
      )}
      <div className="staff-actions">
        {links.expiresAt === undefined ? null : (
          <Button
            onPress={() => saveFile(links.content, `${words.linksFile}.xlsx`)}
          >
            {words.saveAgain}
          </Button>
        )}
        <ActionLink to="/settings/staff-members">{words.toList}</ActionLink>
      </div>
    </section>
  );
}

/** The screen of what `list` would do, and then of the links it gave. */
function ToEnter({
  list: { file, rows },
  columns,
  parent,
  onLeave,
  onAnswer,
}: {
  readonly list: PreviewedList<null>;
  readonly columns: readonly ListColumn[];
  readonly parent: Parent;
  readonly onLeave: () => void;
  readonly onAnswer: (answer: Answer<unknown> | undefined) => void;
}): ReactNode {
  const strings = useStrings();
  const { staffImport: words } = settingsStrings.useStrings();
  const entering = useOperation();
  const [isNewLinks, setIsNewLinks] = useState(false);
  const [links, setLinks] = useState<Links>();

  const enter = async () => {
    const answer = await entering.sendForFile(
      "POST",
      `/v1/staff-members/import${isNewLinks ? "?new_links=true" : ""}`,
      { file: asSeparatedValues(columns, rows), act: words.confirmTitle },
    );
    onAnswer(answer);
    if (answer?.ok !== true) {
      return;
    }
    renewActorNames();
    const [, ...linked] = readSeparatedValues(await answer.value.text());
    const expiresAt = linked[0]?.cells[EXPIRY];
    const content = await writeWorkbook(
      [
        ...columns.map(({ headings: [heading] }) => heading),
        ...words.linkColumns,
      ],
      linked.map(({ cells }) => [
        ...cells.slice(0, EXPIRY),
        new Date(cells[EXPIRY] ?? ""),
      ]),
    );
    if (expiresAt !== undefined) {
      saveFile(content, `${words.linksFile}.xlsx`);
    }
    const count = new Set(linked.map(({ cells }) => cells[LINK])).size;
    setLinks({ content, count, expiresAt });
  };
  return (
    <Page
      title={links === undefined ? words.toImport(rows.length) : words.title}
      parent={{ ...parent, onFollow: onLeave }}
      lead={links === undefined ? <p>{words.notYet(file)}</p> : undefined}
    >
      {links === undefined ? (
        <div className="staff-section">
          <RefusalNotice refusal={entering.refusal} />
          <Checkbox
            label={words.newLinks}
            description={words.newLinksDescription}
            isSelected={isNewLinks}
            onChange={setIsNewLinks}
          />
          <div className="staff-actions">
            <Button variant="primary" onPress={enter}>
              {words.import(rows.length)}
            </Button>
            <Button variant="text" onPress={onLeave}>
              {strings.cancel}
            </Button>
          </div>
        </div>
      ) : (
        <Imported links={links} />
      )}
    </Page>
  );
}

/** The screen. */
export function ImportStaffMembers(): ReactNode {
  const strings = useStrings();
  const { staffImport: words, staffMembers } = settingsStrings.useStrings();
  const { headings } = listEntryStrings.useStrings();
  const parent = { to: "/settings/staff-members", title: staffMembers.title };
  const list = new Intl.ListFormat(useLanguage());
  const roleNames = Object.entries(strings.roleNames) as [Role, string][];
  const names = list.format(roleNames.map(([, name]) => name));
  /** The roles that `content` names, in this language or as the API does. */
  const rolesOf = (content: string): readonly (Role | undefined)[] =>
    content
      .split(";")
      .map((name) => name.trim().toLowerCase())
      .filter((name) => name !== "")
      .map(
        (name) =>
          roleNames.find(([role, shown]) =>
            [role, shown.toLowerCase()].includes(name),
          )?.[0],
      );
  const columns: readonly ListColumn[] = [
    {
      id: "name",
      headings: [headings.name],
      rule: words.rules.name,
      isRequired: true,
    },
    {
      id: "email_address",
      headings: [headings.email_address],
      rule: words.rules.email_address,
      isRequired: true,
    },
    {
      id: "roles",
      headings: [headings.roles],
      rule: words.rules.roles(names),
      isAccepted: (content) => {
        const roles = rolesOf(content);
        return roles.length > 0 && !roles.includes(undefined);
      },
      isRequired: true,
    },
    {
      id: "examination",
      headings: [headings.examination],
      rule: words.rules.examination,
    },
    { id: "room", headings: [headings.room], rule: words.rules.room },
  ];
  return (
    <ListEntry<null>
      parent={parent}
      columns={columns}
      check={() => Promise.resolve({ ok: true, value: null })}
      confirm={({ rows, ...read }, leave, answered) => (
        <ToEnter
          list={{
            ...read,
            rows: rows.map(({ number, cells }) => ({
              number,
              cells: {
                ...cells,
                roles: rolesOf(cells["roles"] ?? "").join(";"),
              },
            })),
          }}
          columns={columns}
          parent={parent}
          onLeave={leave}
          onAnswer={answered}
        />
      )}
    >
      {(choose, said) => (
        <Page title={words.title} parent={parent}>
          {said}
          <ListSteps
            columns={columns}
            fileName={words.fileName}
            choose={choose("primary")}
          />
          <ul className="staff-notes">
            {words.notes(names).map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
        </Page>
      )}
    </ListEntry>
  );
}
