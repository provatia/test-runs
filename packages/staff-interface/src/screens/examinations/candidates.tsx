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
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import {
  type Changing,
  type Every,
  useChanging,
  useEvery,
  useLoaded,
  usePagedRows,
  usePages,
} from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { ReadInPlace } from "../../api/reads.tsx";
import { errorAt, RefusalNotice, RefusedGroup } from "../../api/refusal.tsx";
import {
  Button,
  headingAfter,
  Popover,
  Row,
  TextField,
  useStableCallback,
} from "../../components/index.ts";
import {
  type AttemptContext,
  contextFaults,
  ContextFields,
  contextMembers,
  contextOf,
  contextRules,
  useContextShown,
} from "../../forms/attempt-context.tsx";
import { Form, useEntered } from "../../forms/form.tsx";
import {
  enteredSeconds,
  writtenSeconds,
} from "../../language/entered-number.ts";
import {
  candidatesStarting,
  CandidatesToAdd,
} from "../../lists/candidate-search.tsx";
import { Listing } from "../../lists/listing.tsx";
import { SearchField } from "../../lists/search-field.tsx";
import { SteadySection } from "../../lists/steady.tsx";
import { candidatesStrings } from "../../locales/candidates/strings.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { ActionLink, Link } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { GROUP, isGroupOfOtherRooms } from "./entering.ts";
import { useFiltered } from "./filtered.ts";
import { offeredPath } from "./offered.ts";
import { GroupChoice } from "./sentence.tsx";

/** What an entry is found by: its candidate, and its room. */
function textOf(entry: Entry): string {
  return `${entry.name ?? ""} ${entry.reference ?? entry.candidate_record} ${entry.room ?? ""}`;
}

/** The pointer of the room in a request that gives one. */
const ROOM = "/room";

/**
 * The entry at `path`, read for the tag a change of it is made on, which
 * `children` changes once it is read: a list gives no tag.
 */
function ReadEntry({
  path,
  children,
}: {
  readonly path: string;
  readonly children: (entry: Entry, changing: Changing<Entry>) => ReactNode;
}): ReactNode {
  const loaded = useLoaded<Entry>(path);
  const changing = useChanging(loaded);
  return changing.value === undefined ? (
    <RefusalNotice refusal={loaded.refusal} />
  ) : (
    children(changing.value, changing)
  );
}

/** What changes an entry, as `ReadEntry` gives it. */
interface EntryChangeProps {
  /** The path of the entry in the API. */
  readonly path: string;
  readonly entry: Entry;
  readonly changing: Changing<Entry>;
  readonly name: string;
  readonly onSaved: () => void;
}

/** What sends a change of the entry at `path`, and the change that is sent. */
function useEntryChange({ path, changing, onSaved }: EntryChangeProps) {
  const say = useToast();
  const saving = useOperation();
  /** Merges `body` into the entry, and says `said` once it is saved. */
  const change = async (body: object, said: string) => {
    const saved = await saving.send<Entry>("PATCH", path, {
      body,
      mediaType: "application/merge-patch+json",
      changes: changing.read,
    });
    if (saved !== undefined) {
      changing.onChanged(saved.value, saved.tag);
      say(said);
      onSaved();
    }
  };
  return { saving, change };
}

/**
 * The room of `entry`, named `name`, which a staff member gives, changes,
 * or takes away; `onSaved` follows a change.
 */
function EntryRoom(entered: EntryChangeProps): ReactNode {
  const { entry, name } = entered;
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { saving, change } = useEntryChange(entered);
  const [room, setRoom] = useEntered(entry.room ?? "");
  const rules = { [ROOM]: words.roomRule };
  const save = (given: string | null) =>
    change({ room: given }, words.roomSaved(name));
  return (
    <div data-stays-open="">
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save(room.trim() === "" ? null : room.trim());
        }}
      >
        <TextField
          label={words.room}
          description={words.roomDescription}
          autoComplete="off"
          value={room}
          onChange={setRoom}
          {...errorAt(saving.refusal, rules, ROOM)}
        />
        <Button variant="primary" type="submit">
          {strings.save}
        </Button>
      </Form>
      {entry.room === null ? null : (
        <Button
          variant="text"
          onPress={() => {
            setRoom("");
            // The operation shows a refusal, and never rejects.
            void save(null);
          }}
        >
          {words.noRoom}
        </Button>
      )}
    </div>
  );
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
  readonly onAdd: (records: readonly ListedCandidateRecord[]) => void;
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

/** A test part or section a candidate may be given time of their own in. */
interface OutlinedUnit {
  readonly identifier: string;
  readonly title: string;
}

/** The test parts and sections of `test`, in order. */
function unitsOf(test: Test): readonly OutlinedUnit[] {
  return test.parts.flatMap((part) => [
    { identifier: part.identifier, title: part.title ?? part.identifier },
    ...part.sections.map((section) => ({
      identifier: section.identifier,
      title: section.title ?? section.identifier,
    })),
  ]);
}

/**
 * The time of their own that the candidate of `entry`, named `name`, is given
 * in each of `units`, until their attempt starts.
 */
function EntryTime({
  units,
  ...entered
}: EntryChangeProps & {
  /** The test parts and sections of the test, each by its identifier. */
  readonly units: readonly OutlinedUnit[];
}): ReactNode {
  const { entry, name } = entered;
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { saving, change } = useEntryChange(entered);
  const held = entry.additional_seconds ?? {};
  const [times, setTimes] = useEntered<Readonly<Record<string, string>>>(
    Object.fromEntries(
      Object.entries(held).map(([unit, seconds]) => [
        unit,
        writtenSeconds(seconds),
      ]),
    ),
  );
  if (entry.attempt_count > 0) {
    return (
      <>
        <p>
          {Object.keys(held).length === 0
            ? words.noAdditionalTime
            : words.additionalTimeFixed}
        </p>
        {units.map(({ identifier, title }) =>
          held[identifier] === undefined ? null : (
            <p key={identifier}>
              <span lang="">{title}</span>: {writtenSeconds(held[identifier])}
            </p>
          ),
        )}
      </>
    );
  }
  const rules = { "/additional_seconds": words.additionalTimeRule };
  const save = () => {
    const seconds = Object.fromEntries(
      Object.entries(times)
        .filter(([, time]) => time.trim() !== "")
        .map(([unit, time]) => [unit, enteredSeconds(time)]),
    );
    return change(
      {
        additional_seconds: Object.keys(seconds).length === 0 ? null : seconds,
      },
      words.contextSaved(name),
    );
  };
  return (
    <div data-stays-open="">
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save();
        }}
      >
        <fieldset className="staff-group">
          <legend>{words.additionalTime}</legend>
          <p>{words.additionalTimeDescription}</p>
          {errorAt(saving.refusal, rules, "/additional_seconds")
            .errorMessage === undefined ? null : (
            <RefusedGroup>{words.additionalTimeRule}</RefusedGroup>
          )}
          {units.map(({ identifier, title }) => (
            <TextField
              key={identifier}
              label={words.additionalTimeOf(title)}
              inputMode="numeric"
              autoComplete="off"
              value={times[identifier] ?? ""}
              onChange={(time) => {
                setTimes({ ...times, [identifier]: time });
              }}
            />
          ))}
        </fieldset>
        <Button variant="primary" type="submit">
          {strings.save}
        </Button>
      </Form>
    </div>
  );
}

/**
 * What the items read of the candidate of `entry`, named `name`, in the
 * place of what the examination states, changed by a merge patch that
 * removes with `null` what was emptied.
 */
function EntryContext(entered: EntryChangeProps): ReactNode {
  const { entry, name } = entered;
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { saving, change } = useEntryChange(entered);
  const [context, setContext] = useEntered<AttemptContext>(
    contextOf(undefined, entry.context_values),
  );
  const rules = contextRules(context, strings);
  const save = async () => {
    const faults = contextFaults(context);
    if (faults.length > 0) {
      saving.refuse(...faults);
      return;
    }
    await change(
      {
        context_values: {
          ...Object.fromEntries(
            Object.keys(entry.context_values ?? {})
              .filter((held) => !context.others.includes(held))
              .map((held) => [held, null]),
          ),
          ...contextMembers(context).context_values,
        },
      },
      words.contextSaved(name),
    );
  };
  // The popover stays open as its buttons are pressed, so that what was
  // saved, or refused, is said where it was entered.
  return (
    <div data-stays-open="">
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save();
        }}
      >
        <ContextFields
          context={context}
          rules={rules}
          refusal={saving.refusal}
          onChange={setContext}
        />
        <Button variant="primary" type="submit">
          {strings.save}
        </Button>
      </Form>
    </div>
  );
}

/**
 * The time of their own of an entry in the parts and sections of the test at
 * `test`, both read as it is opened.
 */
function ReadEntryTime({
  test,
  path,
  name,
  onSaved,
}: Omit<EntryChangeProps, "entry" | "changing"> & {
  /** The path of the test in the API. */
  readonly test: string;
}): ReactNode {
  const { value, refusal, retry } = useLoaded<Test>(test, { isAside: true });
  return (
    <ReadEntry path={path}>
      {(entry, changing) =>
        value === undefined ? (
          <ReadInPlace
            isAwaited={refusal === undefined}
            refusal={refusal}
            onRetry={retry}
          />
        ) : (
          <EntryTime
            path={path}
            entry={entry}
            changing={changing}
            name={name}
            units={unitsOf(value)}
            onSaved={onSaved}
          />
        )
      }
    </ReadEntry>
  );
}

/**
 * The button that opens what the questions read of the candidate of `entry`,
 * where they read anything of them.
 */
function EntryContextControl({
  path,
  entry,
  name,
  isDeclared,
  onSaved,
}: Omit<EntryChangeProps, "changing"> & {
  /** Whether the test declares context variables. */
  readonly isDeclared: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const isShown = useContextShown(
    isDeclared,
    entry.context_values !== undefined,
  );
  return isShown ? (
    <Popover
      label={words.entryContext}
      name={words.entryContextOf(name)}
      look="text"
    >
      <ReadEntry path={path}>
        {(read, changing) => (
          <EntryContext
            path={path}
            entry={read}
            changing={changing}
            name={name}
            onSaved={onSaved}
          />
        )}
      </ReadEntry>
    </Popover>
  ) : null;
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
    undo?: () => void,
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
  // The operations show their refusals, and never reject.
  const remove = useStableCallback((entry: Entry, name: string) => {
    const focusAfter = headingAfter();
    void carryOut("DELETE", entry.id, words.removed(name), () => {
      void enterAgain(entry);
    }).then((isRemoved) => {
      // The button pressed goes with its row.
      if (isRemoved) {
        focusAfter({ preventScroll: true });
      }
    });
  });
  const reinstate = useStableCallback((entry: Entry, name: string) => {
    void carryOut("POST", `${entry.id}/reinstatement`, words.reinstated(name));
  });
  const withdraw = useStableCallback((entry: Entry, name: string) => {
    void carryOut(
      "POST",
      `${entry.id}/withdrawal`,
      words.withdrawn(name),
      () => {
        reinstate(entry, name);
      },
    );
  });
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
                  <>
                    <Popover
                      label={words.room}
                      name={words.roomOf(name)}
                      look="text"
                    >
                      <ReadEntry path={`${path}/${entry.id}`}>
                        {(read, changing) => (
                          <EntryRoom
                            path={`${path}/${entry.id}`}
                            entry={read}
                            changing={changing}
                            name={name}
                            onSaved={reload}
                          />
                        )}
                      </ReadEntry>
                    </Popover>
                    <Popover
                      label={words.additionalTime}
                      name={words.additionalTimeFor(name)}
                      look="text"
                    >
                      <ReadEntryTime
                        test={test}
                        path={`${path}/${entry.id}`}
                        name={name}
                        onSaved={reload}
                      />
                    </Popover>
                    <EntryContextControl
                      path={`${path}/${entry.id}`}
                      entry={entry}
                      name={name}
                      isDeclared={isDeclared}
                      onSaved={reload}
                    />
                  </>
                ) : null}
                {act === undefined ? null : (
                  <Button
                    label={act.name}
                    variant="text"
                    onPress={() => {
                      act.carryOut(entry, name);
                    }}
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
            <GroupChoice
              onChoose={({ id: group }) => {
                // The operation shows a refusal, and never rejects.
                void add({ group });
              }}
            />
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
          onAdd={(records) => {
            // The operation shows a refusal, and never rejects.
            void add({ candidate_records: records.map(({ id }) => id) });
          }}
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
