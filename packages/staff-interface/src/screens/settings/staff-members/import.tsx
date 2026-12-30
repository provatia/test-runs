/**
 * Entering staff members from a list, and the file of the invitation links it
 * gave, which is saved at once and, until the screen is left, as often as it
 * is asked for, with new links for whoever was given one before
 * (`specs/platform/staff-interface/settings` "File of invitation links").
 */
import type { Answer, Role } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { renewActorNames } from "../../../api/actor-names.tsx";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Notice } from "../../../components/index.ts";
import { saveFile } from "../../../forms/file-button.tsx";
import {
  AsRead,
  asSeparatedValues,
  ListEntry,
  ListSteps,
  type PreviewedList,
} from "../../../forms/list-entry.tsx";
import { headingAfter } from "../../../heading.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  listEntryStrings,
  settingsStrings,
} from "../../../locales/part-strings.ts";
import { Page, type Parent } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import type { ListColumn, ListRow } from "../../../spreadsheets/lists.ts";
import { readSeparatedValues } from "../../../spreadsheets/separated-values.ts";
import { writeWorkbook } from "../../../spreadsheets/workbook.ts";
import { shownEnd } from "../../../time/shown.ts";

/** A row of a list whose staff member has not set up their sign-in. */
interface InvitedRow extends ListRow {
  /** The invitation link that was given here, or nothing. */
  readonly link: string;
  /** When their link expires, or nothing if they have none that works. */
  readonly expiresAt: string;
}

/** The rows of `text`, the answer to an import of rows of `columns`. */
function invitedRows(
  text: string,
  columns: readonly ListColumn[],
): readonly InvitedRow[] {
  const [, ...rows] = readSeparatedValues(text);
  return rows.map(({ number, cells }) => ({
    number,
    cells: Object.fromEntries(
      columns.map(({ id }, place) => [id, cells[place] ?? ""]),
    ),
    link: cells[columns.length] ?? "",
    expiresAt: cells[columns.length + 1] ?? "",
  }));
}

/** How many staff members `rows` name, by their addresses. */
function peopleIn(rows: readonly ListRow[]): number {
  const addresses = rows.map(({ cells }) => cells["email_address"]);
  return new Set(addresses.map((address) => address?.toLowerCase())).size;
}

/** The screen of what `list` would do, and then of the links it gave. */
function ToEnter({
  list,
  columns,
  rolesOf,
  parent,
  onLeave,
  onAnswer,
}: {
  readonly list: PreviewedList<null>;
  readonly columns: readonly ListColumn[];
  /** The roles that a cell names. */
  readonly rolesOf: (content: string) => readonly (Role | undefined)[];
  readonly parent: Parent;
  readonly onLeave: () => void;
  readonly onAnswer: (answer: Answer<unknown> | undefined) => void;
}): ReactNode {
  const strings = useStrings();
  const { staffImport: words } = settingsStrings.useStrings();
  const language = useLanguage();
  const entering = useOperation();
  const { file, rows } = list;
  const [invited, setInvited] = useState<readonly InvitedRow[]>();
  const linked = (invited ?? []).filter(({ link }) => link !== "");
  const waiting = (invited ?? []).filter(({ link }) => link === "");

  const save = async (given: readonly InvitedRow[]) => {
    const content = await writeWorkbook(
      [
        ...columns.map(({ headings: [heading] }) => heading),
        ...words.linkColumns,
      ],
      given.map(({ cells, link, expiresAt }) => [
        ...columns.map(({ id }) => cells[id] ?? ""),
        link,
        new Date(expiresAt),
      ]),
    );
    saveFile(content, `${words.linksFile}.xlsx`);
  };
  /** Enters `entered`, and shows the links it gave after those shown. */
  const enter = async (entered: readonly ListRow[], query = "") => {
    const named = entered.map(({ number, cells }) => ({
      number,
      cells: { ...cells, roles: rolesOf(cells["roles"] ?? "").join(";") },
    }));
    const answer = await entering.sendForFile(
      "POST",
      `/v1/staff-members/import${query}`,
      { file: asSeparatedValues(columns, named), act: words.confirmTitle },
    );
    if (answer?.ok === true) {
      renewActorNames();
      const answered = invitedRows(await answer.value.text(), columns);
      const given = answered.filter(({ link }) => link !== "");
      if (given.length > 0) {
        await save([...linked, ...given]);
      }
      setInvited([...linked, ...answered]);
    }
    return answer;
  };
  const giveNewLinks = async () => {
    const focusAfter = headingAfter();
    await enter(waiting, "?new_links=true");
    focusAfter();
  };
  return (
    <Page
      title={invited === undefined ? words.toImport(rows.length) : words.title}
      parent={{ ...parent, onFollow: onLeave }}
      lead={
        invited === undefined && entering.refusal === undefined ? (
          <p>{words.notYet(file)}</p>
        ) : undefined
      }
    >
      <div className="staff-section">
        <RefusalNotice refusal={entering.refusal} />
        {invited === undefined ? (
          <>
            <AsRead list={list} />
            <div className="staff-actions">
              <Button
                variant="primary"
                onPress={async () => {
                  onAnswer(await enter(rows));
                }}
              >
                {words.import(rows.length)}
              </Button>
              <Button variant="text" onPress={onLeave}>
                {strings.cancel}
              </Button>
            </div>
          </>
        ) : (
          <>
            <Notice>
              {linked[0] !== undefined
                ? words.links(
                    peopleIn(linked),
                    shownEnd(linked[0].expiresAt, language),
                  )
                : waiting.length > 0
                  ? words.entered
                  : words.noLinks}
            </Notice>
            {linked.length === 0 ? null : (
              <>
                <p>{words.handOut}</p>
                <Button onPress={() => save(linked)}>{words.saveAgain}</Button>
              </>
            )}
            {waiting.length === 0 ? null : (
              <>
                <p>{words.waiting(peopleIn(waiting))}</p>
                <Button onPress={giveNewLinks}>
                  {words.newLinks(peopleIn(waiting))}
                </Button>
              </>
            )}
            <ActionLink to="/settings/staff-members">{words.toList}</ActionLink>
          </>
        )}
      </div>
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
      confirm={(list, leave, answered) => (
        <ToEnter
          list={list}
          columns={columns}
          rolesOf={rolesOf}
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
