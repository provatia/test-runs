/**
 * Importing staff members from a file of comma-separated values, and the
 * file of the invitation links it gave, which is saved at once and, until
 * the screen is left, as often as it is asked for
 * (`specs/platform/staff-interface` "File of invitation links").
 */
import { type ReactNode, useState } from "react";

import { useRenewActorNames } from "../../../api/actor-names.tsx";
import type { Operation } from "../../../api/operation.ts";
import { Button, Checkbox, Notice, Table } from "../../../components/index.ts";
import { CsvImport, type SentFile } from "../../../forms/csv-import.tsx";
import { saveFile } from "../../../forms/file-button.tsx";
import { shownMoment } from "../../../language/time.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/settings/strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";
import { ROLES } from "./roles-field.tsx";

/** A file of three rows, as the import takes it. */
const EXAMPLE = `name,email_address,roles,examination,room
"Santoso, Budi",budi@example.org,marker;author,,
Sari Dewi,sari@example.org,invigilator,Final 2027,Lab 2
Sari Dewi,sari@example.org,invigilator,Final 2027,Lab 3`;

/** The file of the invitation links that an import gave. */
interface LinksFile {
  readonly content: Blob;
  /** How many staff members it holds a link of. */
  readonly count: number;
  /** When the links expire, unless it holds none. */
  readonly expiresAt: string | undefined;
}

/** The file `content`, whose rows each end with a link and its expiry. */
async function linksFileOf(content: Blob): Promise<LinksFile> {
  const ends = [
    ...(await content.text()).matchAll(/,(https?:[^,\s]+),([^,\s]+)\r$/gm),
  ];
  return {
    content,
    count: new Set(ends.map(([, link]) => link)).size,
    expiresAt: ends[0]?.[2],
  };
}

/** What an import gave: its file of links, or that there was none to give. */
function Imported({ file }: { readonly file: LinksFile }): ReactNode {
  const { staffImport: words } = settingsStrings.useStrings();
  const language = useLanguage();
  return (
    <section className="staff-section">
      {file.expiresAt === undefined ? (
        <Notice>{words.noLinks}</Notice>
      ) : (
        <>
          <Notice>
            {words.links(file.count, shownMoment(file.expiresAt, language))}
          </Notice>
          <p>{words.handOut}</p>
        </>
      )}
      <div className="staff-actions">
        {file.expiresAt === undefined ? null : (
          <Button
            onPress={() => {
              saveFile(file.content, `${words.linksFile}.csv`);
            }}
          >
            {words.saveAgain}
          </Button>
        )}
        <ActionLink to="/settings/staff-members">{words.toList}</ActionLink>
      </div>
    </section>
  );
}

/** The screen. */
export function ImportStaffMembers(): ReactNode {
  const strings = useStrings();
  const { staffImport: words, staffMembers } = settingsStrings.useStrings();
  const renewNames = useRenewActorNames();
  const [isNewLinks, setIsNewLinks] = useState(false);

  const send = async (importing: Operation, file: SentFile) => {
    const answer = await importing.sendForFile(
      "POST",
      `/v1/staff-members/import${isNewLinks ? "?new_links=true" : ""}`,
      { file, act: words.confirmTitle },
    );
    if (answer === undefined) {
      return undefined;
    }
    renewNames();
    setIsNewLinks(false);
    const links = await linksFileOf(answer.value);
    if (links.count > 0) {
      saveFile(links.content, `${words.linksFile}.csv`);
    }
    return links;
  };

  return (
    <CsvImport<LinksFile>
      parent={{ to: "/settings/staff-members", title: staffMembers.title }}
      fileDescription={words.fileDescription}
      fields={
        <Checkbox
          label={words.newLinks}
          description={words.newLinksDescription}
          isSelected={isNewLinks}
          onChange={setIsNewLinks}
        />
      }
      send={send}
      example={EXAMPLE}
      notes={words.notes}
      help={
        <Table
          label={words.roles}
          columns={[
            {
              id: "name",
              name: words.roleInFile,
              isRowHeader: true,
              cell: (role) => <code>{role}</code>,
            },
            {
              id: "role",
              name: words.role,
              cell: (role) => strings.roleNames[role],
            },
          ]}
          rows={ROLES}
          rowKey={(role) => role}
        />
      }
    >
      {(file) => <Imported file={file} />}
    </CsvImport>
  );
}
