/**
 * Who takes an examination: the candidates entered, each with where they
 * stand, the room they sit in, and what its items read of them, such as the
 * subjects they chose, and, until it is closed, entering more, a group at a
 * time or one by one, in a room where one is given.
 * One who will not take it is taken off a draft, and withdrawn from a
 * published examination, where the withdrawal can be taken back.
 */
import type {
  AddedEntries,
  Entry,
  ExaminationInFull,
  ListedCandidateRecord,
  Scope,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import {
  type Every,
  useEvery,
  usePagedRows,
  usePages,
} from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../api/refusal.tsx";
import {
  type Act,
  Button,
  Popover,
  Row,
  TextField,
} from "../../components/index.ts";
import { headingAfter } from "../../heading.ts";
import {
  candidatesStarting,
  CandidatesToAdd,
} from "../../lists/candidate-search.tsx";
import { Listing } from "../../lists/listing.tsx";
import { SearchField } from "../../lists/search-field.tsx";
import { SteadySection } from "../../lists/steady.tsx";
import { useStrings } from "../../locales/localization.tsx";
import {
  candidatesStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { ActionLink, Link } from "../../navigation/routing.tsx";
import { useStableCallback } from "../../stable-callback.ts";
import { useToast } from "../../toast.tsx";
import { GROUP, isGroupOfOtherRooms, ROOM } from "./entering.ts";
import { EntryChanges } from "./entry-changes.tsx";
import { useFiltered } from "./filtered.ts";
import { offeredPath } from "./offered.ts";
import { GroupChoice } from "./sentence.tsx";

/** What an entry is found by: its candidate, and its room. */
function textOf(entry: Entry): string {
  return `${entry.name ?? ""} ${entry.reference ?? entry.candidate_record} ${entry.room ?? ""}`;
}

/** The candidates of the organisation that are not entered, to be added. */
function NotEntered({
  sought,
  entered,
  isAlone,
  onAdd,
}: {
  /** The start of a name or a reference. */
  readonly sought: string;
  /** The candidate records entered. */
  readonly entered: ReadonlySet<string>;
  /** Whether nobody who is entered has it. */
  readonly isAlone: boolean;
  readonly onAdd: Act<[records: readonly ListedCandidateRecord[]]>;
}): ReactNode {
  const candidateWords = candidatesStrings.useStrings();
  const found = usePages<ListedCandidateRecord>(candidatesStarting(sought));
  const rows = found.rows?.filter(({ id }) => !entered.has(id));
  const label = examinationsStrings.useStrings().examinations.notEnteredYet;
  if (rows?.length === 0 && !found.hasOthers) {
    // Those of the search before may all be entered.
    return isAlone && !found.isOfEarlierList ? (
      <p>{candidateWords.noMatch}</p>
    ) : null;
  }
  return (
    <section className="staff-section">
      <h2>{label}</h2>
      <CandidatesToAdd
        label={label}
        pages={{ ...found, rows }}
        emptyText=""
        onAdd={onAdd}
      />
    </section>
  );
}

/**
 * The candidates entered in `examination`, and one field that finds both
 * them and, while entries may be added, those to add.
 */
function Entered({
  examination,
  scopes,
  isOpen,
  listed,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly scopes: readonly Scope[];
  /** Whether entries may be added and withdrawn. */
  readonly isOpen: boolean;
  /** The entries, as they are read. */
  readonly listed: Every<Entry>;
  readonly onChanged: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const say = useToast();
  const path = `/v1/examinations/${examination.id}/entries`;
  const isDraft = examination.state === "draft";
  const test = offeredPath(examination.test, examination.test_version);
  // Where the kernel did not say in time, a value may be needed.
  const isDeclared = examination.declares_context_variables ?? true;
  const { entries, isRead, refusal: unread, reload } = listed;
  const { found, sought, onSearch } = useFiltered(entries, textOf);
  const pages = usePagedRows(sought, isRead ? found : undefined, {
    refusal: unread,
    reload,
  });
  const changing = useOperation({ isOfRows: true });
  const adding = useOperation({ isOfRows: true });
  const [room, setRoom] = useState("");
  const given = room.trim();
  const enteredRecords = useMemo(
    () => new Set(entries.map((entry) => entry.candidate_record)),
    [entries],
  );
  const add = async (body: object) => {
    const added = await adding.send<AddedEntries>("POST", path, {
      body: given === "" ? body : { ...body, room: given },
    });
    if (added !== undefined) {
      say(words.entered(added.value.added.length));
      reload();
      onChanged();
    }
  };
  /** Enters the candidate of `entry` again, as it was before its removal. */
  const enterAgain = async ({
    candidate_record: record,
    room: held,
    context_values: values,
    additional_seconds: seconds,
  }: Entry) => {
    const added = await adding.send<AddedEntries>("POST", path, {
      body: {
        candidate_records: [record],
        ...(held === null ? {} : { room: held }),
      },
    });
    const id = added?.value.added[0]?.id;
    if (id !== undefined && (values !== undefined || seconds !== undefined)) {
      // An entry takes these by a change alone, made on what was read.
      const entryPath = `${path}/${id}`;
      const read = await adding.send<Entry>("GET", entryPath);
      if (read !== undefined) {
        await adding.send("PATCH", entryPath, {
          body: { context_values: values, additional_seconds: seconds },
          mediaType: "application/merge-patch+json",
          changes: { tag: read.tag, renew: () => Promise.resolve() },
        });
      }
    }
    if (added !== undefined) {
      say(words.entered(added.value.added.length));
      reload();
      onChanged();
    }
  };
  const readsCandidates = scopes.includes("candidates:read");
  /** Sends `method` to the path of an entry, and says what that did. */
  const carryOut = async (
    method: "POST" | "DELETE",
    entryPath: string,
    said: string,
    undo?: Act,
  ) => {
    const done = await changing.send(method, `${path}/${entryPath}`, {
      isAnew: true,
    });
    if (done !== undefined) {
      say(said, undo);
    }
    reload();
    onChanged();
    return done !== undefined;
  };
  const remove = useStableCallback(async (entry: Entry, name: string) => {
    const focusAfter = headingAfter();
    const isRemoved = await carryOut(
      "DELETE",
      entry.id,
      words.removed(name),
      () => enterAgain(entry),
    );
    // The button pressed goes with its row.
    if (isRemoved) {
      focusAfter({ preventScroll: true });
    }
  });
  const reinstate = useStableCallback((entry: Entry, name: string) =>
    carryOut("POST", `${entry.id}/reinstatement`, words.reinstated(name)),
  );
  const withdraw = useStableCallback((entry: Entry, name: string) =>
    carryOut("POST", `${entry.id}/withdrawal`, words.withdrawn(name), () =>
      reinstate(entry, name),
    ),
  );
  const row = useCallback(
    (entry: Entry) => {
      const reference = entry.reference ?? entry.candidate_record;
      const name = entry.name ?? reference;
      // The API withdraws no entry that waits or has an open attempt.
      const act = !isOpen
        ? undefined
        : isDraft
          ? {
              label: words.remove,
              name: words.removeCandidate(name),
              carryOut: remove,
            }
          : entry.state === "withdrawn"
            ? {
                label: words.reinstate,
                name: words.reinstateCandidate(name),
                carryOut: reinstate,
              }
            : entry.state === "absent" ||
                entry.state === "completed" ||
                (entry.state === "admitted" && !entry.attempt_open)
              ? {
                  label: words.withdraw,
                  name: words.withdrawCandidate(name),
                  carryOut: withdraw,
                }
              : undefined;
      return (
        <Row
          title={
            readsCandidates ? (
              <Link to={`/candidates/${entry.candidate_record}`}>{name}</Link>
            ) : (
              name
            )
          }
          actions={
            !isOpen && act === undefined ? undefined : (
              <>
                {isOpen ? (
                  <EntryChanges
                    path={`${path}/${entry.id}`}
                    entry={entry}
                    name={name}
                    test={test}
                    isDeclared={isDeclared}
                    onSaved={reload}
                  />
                ) : null}
                {act === undefined ? null : (
                  <Button
                    label={act.name}
                    variant="text"
                    onPress={() => act.carryOut(entry, name)}
                  >
                    {act.label}
                  </Button>
                )}
              </>
            )
          }
        >
          {reference}
          {entry.room === null ? null : `, ${words.inRoom(entry.room)}`}
          {isDraft ? null : `, ${words.entryStates[entry.state]}`}
          {entry.state === "withdrawn" && entry.attempt_count > 0
            ? `. ${words.finishedIsKept}`
            : null}
        </Row>
      );
    },
    [
      words,
      readsCandidates,
      isOpen,
      isDraft,
      remove,
      withdraw,
      reinstate,
      path,
      reload,
      test,
      isDeclared,
    ],
  );
  const isSought = sought !== "";
  const { groupOfOtherRooms } = words;
  return (
    <>
      <RefusalNotice
        refusal={adding.refusal ?? changing.refusal}
        rules={{
          [ROOM]: words.roomRule,
          ...(isGroupOfOtherRooms(adding.refusal)
            ? { [GROUP]: groupOfOtherRooms, not_assigned: groupOfOtherRooms }
            : {}),
        }}
        isOfRows
      />
      {isOpen ? (
        <div className="staff-find">
          <SearchField label={words.findOrAdd} onSearch={onSearch} />
          <TextField
            label={words.roomOfAdded}
            autoComplete="off"
            value={room}
            onChange={setRoom}
            {...errorAt(adding.refusal, { [ROOM]: words.roomRule }, ROOM)}
          />
          <Popover label={words.addGroup} isFinal>
            <GroupChoice onChoose={({ id: group }) => add({ group })} />
          </Popover>
        </div>
      ) : entries.length < 10 ? null : (
        <SearchField label={strings.findPerson} onSearch={onSearch} />
      )}
      {entries.length === 0 || (isSought && found.length === 0) ? null : (
        <SteadySection>
          <h2>
            {words.enteredCount(isSought ? found.length : entries.length)}
          </h2>
          <Listing
            label={words.entries}
            pages={pages}
            rowKey={({ id }) => id}
            emptyText={strings.nobodyFound}
          >
            {row}
          </Listing>
        </SteadySection>
      )}
      {isOpen && isSought ? (
        <NotEntered
          sought={sought}
          entered={enteredRecords}
          isAlone={found.length === 0}
          onAdd={(records) =>
            add({ candidate_records: records.map(({ id }) => id) })
          }
        />
      ) : null}
    </>
  );
}

/** The screen of the candidates of the examination `id`. */
export function ExaminationCandidates({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { value, refusal, reload } = useLoaded<ExaminationInFull>(
    `/v1/examinations/${id}`,
  );
  const listed = useEvery<Entry>(`/v1/examinations/${id}/entries`);
  const parent = {
    to: `/examinations/${id}`,
    title: value?.title ?? strings.areas.examinations,
  };
  if (value === undefined) {
    return (
      <UnreadPage
        title={strings.areas.candidates}
        parent={parent}
        refusal={refusal}
      />
    );
  }
  const isOpen =
    scopes.includes("examinations:write") && value.state !== "closed";
  return (
    <Page
      title={strings.areas.candidates}
      parent={parent}
      lead={
        value.entries === 0 && !isOpen ? (
          <p>{words.nobodyEntered}</p>
        ) : undefined
      }
      actions={
        value.state === "draft" && value.entries > 0 ? (
          <ActionLink to={parent.to} variant="primary">
            {words.doneAdding}
          </ActionLink>
        ) : undefined
      }
    >
      <Entered
        examination={value}
        scopes={scopes}
        isOpen={isOpen}
        listed={listed}
        onChanged={reload}
      />
    </Page>
  );
}
