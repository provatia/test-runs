/**
 * The access codes of an examination, each with the candidate it is for: to
 * be handed out as slips that are printed and cut, with the candidate's room
 * and, where the organisation holds photos, their photo, read out, sent as a
 * link, or saved as a file, and each replaced when another candidate has
 * seen it. The audit trail records that they, and each photo, were shown.
 */
import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
  ReplacedAccessCode,
} from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { useEvery, usePagedRows } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Row } from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { saveFile } from "../../forms/file-button.tsx";
import { grouped } from "../../language/grouped.ts";
import { Listing } from "../../lists/listing.tsx";
import { SearchField } from "../../lists/search-field.tsx";
import { useStrings } from "../../locales/localization.tsx";
import {
  examinationsStrings,
  listEntryStrings,
} from "../../locales/part-strings.ts";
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
  usePrinting,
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

/** The codes `codes` of `examination`. */
function Codes({
  examination,
  codes,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly codes: readonly DisclosedAccessCode[];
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
  const replace = useStableCallback(async (code: DisclosedAccessCode) => {
    const answer = await replacing.send<ReplacedAccessCode>(
      "POST",
      `/v1/examinations/${id}/entries/${code.entry}/access-code`,
    );
    if (answer !== undefined) {
      say(words.codeReplaced(holder(code)));
      onChanged();
    }
  });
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
                confirmation={{
                  title: words.replaceCodeTitle(holder(code)),
                  consequences: words.replaceCodeConsequences,
                }}
                onConfirm={() => replace(code)}
              />
            ) : null}
          </>
        }
      >
        {code.reference}
      </Row>
    ),
    [strings, words, isOpen, copyLink, replace, holder],
  );
  return (
    <>
      <RefusalNotice refusal={replacing.refusal} isOfRows />
      {codes.length < 10 && sought === "" ? null : (
        <SearchField
          label={strings.findPerson}
          sought={sought}
          onSearch={onSearch}
        />
      )}
      <Listing
        label={words.accessCodes}
        pages={pages}
        rowKey={({ entry }) => entry}
        emptyText={codes.length === 0 ? strings.nobody : strings.nobodyFound}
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
  const path = `/v1/examinations/${id}`;
  const examination = useLoaded<ExaminationInFull>(path);
  const disclosed = useEvery<DisclosedAccessCode>(`${path}/access-codes`);
  const room = useQuery().get("room");
  const photo = useSlipPhoto(examination.value, me);
  const { isAwaitingPrint, print, onPhotosRead } = usePrinting();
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
  const codes = handedOut(
    disclosed.entries.filter((code) => room === null || code.room === room),
  );
  const save = async () => {
    const workbook = await writeWorkbook(
      [
        headings.reference,
        headings.name,
        headings.room,
        words.entryNumber,
        words.accessCode,
        words.entryLink,
      ],
      codes.map((code) => [
        code.reference,
        code.name,
        code.room ?? undefined,
        code.entry_number,
        grouped(code.access_code),
        code.entry_url,
      ]),
    );
    saveFile(workbook, `${words.accessCodesFile}.xlsx`);
  };
  // A staff member bound to rooms of the examination prints theirs alone.
  const ofExamination = me.assignments.filter(
    (assignment) => assignment.examination === id,
  );
  const isBound =
    !me.roles.includes("administrator") &&
    examination.value.rooms.length > 0 &&
    ofExamination.length > 0 &&
    ofExamination.every(({ room }) => room !== null);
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
            <Button
              variant="primary"
              onPress={() => print(photo.is === "printed" && codes.length > 0)}
            >
              {words.print}
            </Button>
          </>
        }
      >
        <Codes
          examination={examination.value}
          codes={codes}
          onChanged={disclosed.reload}
        />
      </Page>
      <Slips
        codes={codes}
        title={read.title}
        hoursIn={(held) => hoursOf(read, held)}
        photo={photo}
        isAwaitingPrint={isAwaitingPrint}
        othersElsewhere={isBound ? words.otherRoomsPrinted : undefined}
        onPhotosRead={onPhotosRead}
      />
    </>
  );
}
