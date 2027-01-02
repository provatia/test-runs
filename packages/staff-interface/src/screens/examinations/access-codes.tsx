/**
 * The access codes of an examination, each with the candidate it is for: to
 * be handed out as slips that are printed and cut, with the candidate's room
 * and groups and, where the organisation holds photos, their photo, read out,
 * sent as a link, or saved as a file, of one group alone where one is chosen,
 * and each replaced when another candidate has seen it. The audit trail
 * records that they, and each photo, were shown.
 */
import type {
  DisclosedAccessCode,
  Entry,
  ExaminationInFull,
  Me,
  ReplacedAccessCode,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useRef, useState } from "react";

import { request } from "../../api/api.ts";
import { useEvery, usePagedRows } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Checkbox, Row, Select } from "../../components/index.ts";
import {
  type Confirmation,
  ConfirmedButton,
} from "../../forms/confirmed-button.tsx";
import { saveFile } from "../../forms/file-button.tsx";
import { byName } from "../../language/by-name.ts";
import { grouped } from "../../language/grouped.ts";
import { Listing } from "../../lists/listing.tsx";
import { SearchField } from "../../lists/search-field.tsx";
import type { Language } from "../../locales/locale.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  examinationsStrings,
  listEntryStrings,
} from "../../locales/part-strings.ts";
import { useKept } from "../../navigation/kept.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useQuery } from "../../navigation/routing.tsx";
import { writeWorkbook } from "../../spreadsheets/workbook.ts";
import { useStableCallback } from "../../stable-callback.ts";
import { useToast } from "../../toast.tsx";
import { useFiltered } from "./filtered.ts";
import { hoursOf } from "./rooms/rooms.ts";
import {
  entryAddress,
  handedOut,
  holderOf,
  Slips,
  useCopyLink,
  useSlipPhoto,
} from "./slips.tsx";

/** What a code is found by. */
function textOf({
  name,
  reference,
  entry_number: number,
}: DisclosedAccessCode): string {
  return [name, reference, number]
    .filter((part) => part !== undefined)
    .join(" ");
}

/** Stands for no group among their names, none of which holds a semicolon. */
const NO_GROUP = ";";

/** The groups of `code`, by which it is handed out. */
function groupsOfOne({ groups = [] }: DisclosedAccessCode): readonly string[] {
  return groups.length === 0 ? [NO_GROUP] : groups;
}

/**
 * The groups by which `codes` are handed out, by name, and then that of those
 * in none: nothing where one of these holds them all.
 */
function groupsOf(
  codes: readonly DisclosedAccessCode[],
  language: Language,
): readonly string[] {
  const groups = new Set(codes.flatMap(groupsOfOne));
  const isUngrouped = groups.delete(NO_GROUP);
  const names = byName([...groups], (name) => name, language);
  const all = isUngrouped ? [...names, NO_GROUP] : names;
  return all.length > 1 ? all : [];
}

/**
 * What replacing the code of `name` does to whoever takes the test with it,
 * and the choice to stop them, which the platform cannot make: it does not
 * know who entered.
 */
function CodeInUse({
  name,
  onChange,
}: {
  readonly name: string;
  readonly onChange: (isStopped: boolean) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const [isStopped, setIsStopped] = useState(false);
  return (
    <>
      <p>{words.replaceCodeConsequences}</p>
      <p>{words.codeInUse}</p>
      <Checkbox
        label={words.stopOther(name)}
        description={words.stopOtherDescription(name)}
        isSelected={isStopped}
        onChange={(isSelected) => {
          setIsStopped(isSelected);
          onChange(isSelected);
        }}
      />
    </>
  );
}

function Codes({
  examination,
  codes,
  groupChoice,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly codes: readonly DisclosedAccessCode[];
  /** The field that limits the codes to a group, where there are several. */
  readonly groupChoice: ReactNode;
  readonly onChanged: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const say = useToast();
  const replacing = useOperation({ isOfRows: true });
  const { id, state } = examination;
  const isOpen = state === "published";
  const { found, sought, onSearch } = useFiltered(codes, textOf);
  const pages = usePagedRows(sought, found, {
    refusal: undefined,
    reload: onChanged,
  });
  const holder = useCallback(
    (code: DisclosedAccessCode) => holderOf(code, words.entryNumbered),
    [words],
  );
  const stops = useRef(false);
  const replace = useStableCallback(async (code: DisclosedAccessCode) => {
    const answer = await replacing.send<ReplacedAccessCode>(
      "POST",
      `/v1/examinations/${id}/entries/${code.entry}/access-code`,
      stops.current ? { body: { include_open_attempt: true } } : {},
    );
    if (answer !== undefined) {
      say(words.codeReplaced(holder(code)));
    }
    // Refused where whoever writes could not be stopped, with a new code.
    onChanged();
  });
  /** What is asked before `code` is replaced, with which somebody writes if `isInUse`. */
  const askingOf = useStableCallback(
    (code: DisclosedAccessCode, isInUse: boolean): Confirmation => {
      stops.current = false;
      return {
        title: words.replaceCodeTitle(holder(code)),
        consequences: isInUse ? (
          <CodeInUse
            name={holder(code)}
            onChange={(isStopped) => {
              stops.current = isStopped;
            }}
          />
        ) : (
          words.replaceCodeConsequences
        ),
        readAgain: async () => {
          const now = await request<Entry>(
            "GET",
            `/v1/examinations/${id}/entries/${code.entry}`,
          );
          if (!now.ok) {
            return now;
          }
          return now.value.attempt_open === isInUse
            ? true
            : askingOf(code, now.value.attempt_open);
        },
      };
    },
  );
  const copyLink = useCopyLink();
  const row = useCallback(
    (code: DisclosedAccessCode) => (
      <Row
        title={holder(code)}
        value={<code>{grouped(code.access_code)}</code>}
        actions={
          <>
            <Button
              variant="text"
              label={words.copyLinkOf(holder(code))}
              onPress={() => copyLink(code)}
            >
              {strings.handover.copyLink}
            </Button>
            {isOpen ? (
              <ConfirmedButton
                label={words.replaceCode}
                name={words.replaceCodeOf(holder(code))}
                variant="text"
                confirmation={() => askingOf(code, code.attempt_open)}
                onConfirm={() => replace(code)}
              />
            ) : null}
          </>
        }
      >
        {[code.reference, ...(code.groups ?? [])].join(", ")}
      </Row>
    ),
    [strings, words, isOpen, copyLink, replace, askingOf, holder],
  );
  return (
    <>
      <RefusalNotice refusal={replacing.refusal} isOfRows />
      {codes.length < 10 && sought === "" && groupChoice === null ? null : (
        <SearchField
          label={words.findPerson}
          sought={sought}
          onSearch={onSearch}
        >
          {groupChoice}
        </SearchField>
      )}
      <Listing
        label={words.accessCodes}
        pages={pages}
        rowKey={({ entry }) => entry}
        emptyText={codes.length === 0 ? words.nobody : words.nobodyFound}
      >
        {row}
      </Listing>
    </>
  );
}

/**
 * The screen of the access codes of the examination `id`, for `me`, whose
 * slips hold the photos of the candidates where they may be printed; of one
 * room alone where the address names it.
 */
export function AccessCodeScreen({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Me;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { headings } = listEntryStrings.useStrings();
  const language = useLanguage();
  const path = `/v1/examinations/${id}`;
  const examination = useLoaded<ExaminationInFull>(path);
  const disclosed = useEvery<DisclosedAccessCode>(`${path}/access-codes`);
  const room = useQuery().get("room");
  const [group, setGroup] = useKept("group", "");
  const photo = useSlipPhoto(examination.value, me);
  const [isPrinting, setPrinting] = useState(false);
  const parent = {
    to: `/examinations/${id}`,
    title: examination.value?.title ?? strings.areas.examinations,
  };
  if (
    examination.value === undefined ||
    !disclosed.isRead ||
    disclosed.refusal !== undefined
  ) {
    return (
      <UnreadPage
        title={words.accessCodes}
        parent={parent}
        refusal={examination.refusal ?? disclosed.refusal}
      />
    );
  }
  const { value: read } = examination;
  const every = disclosed.entries.filter(
    (code) => room === null || code.room === room,
  );
  const groups = groupsOf(every, language);
  // The one chosen may have been renamed meanwhile.
  const chosen = groups.includes(group) ? group : "";
  const codes = handedOut(
    chosen === ""
      ? every
      : every.filter((code) => groupsOfOne(code).includes(chosen)),
    language,
  );
  const labelOf = (name: string) =>
    name === NO_GROUP ? words.inNoGroup : name;
  const save = async () => {
    const workbook = await writeWorkbook(
      [
        headings.reference,
        headings.name,
        headings.room,
        headings.groups,
        words.entryNumber,
        words.accessCode,
        words.entryLink,
      ],
      codes.map((code) => [
        code.reference,
        code.name,
        code.room ?? undefined,
        code.groups?.join(";"),
        code.entry_number,
        grouped(code.access_code),
        code.entry_url,
      ]),
    );
    const name = [words.accessCodesFile, parent.title, labelOf(chosen)];
    saveFile(workbook, `${name.join(" ").trimEnd()}.xlsx`);
  };
  return (
    <>
      <Page
        title={words.accessCodes}
        parent={parent}
        lead={
          <>
            {room === null ? null : <p>{words.slipRoom(room)}</p>}
            <p>{words.accessCodesPurpose(entryAddress())}</p>
          </>
        }
        actions={
          <>
            <Button onPress={save}>{words.saveAccessCodes}</Button>
            <Button variant="primary" onPress={() => setPrinting(true)}>
              {chosen === "" ? words.print : words.printSlips(codes.length)}
            </Button>
          </>
        }
      >
        <Codes
          examination={examination.value}
          codes={codes}
          groupChoice={
            groups.length === 0 ? null : (
              <Select
                label={words.group}
                options={[
                  { value: "", label: words.everyGroup },
                  ...groups.map((name) => ({
                    value: name,
                    label: labelOf(name),
                  })),
                ]}
                value={chosen}
                onChange={setGroup}
              />
            )
          }
          onChanged={disclosed.reload}
        />
      </Page>
      <Slips
        codes={codes}
        title={read.title}
        hoursIn={(held) => hoursOf(read, held)}
        photo={photo}
        othersElsewhere={
          examination.value.covers_every_entry
            ? undefined
            : words.otherRoomsPrinted
        }
        isPrinting={isPrinting}
        setPrinting={setPrinting}
      />
    </>
  );
}
