/**
 * What a staff member changes of one entry of an examination, each in a
 * popover of its row: the room, the time of its own in each part and section
 * of the test, and what the questions read of its candidate.
 */
import type { Entry, Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { type Changing, useChanging, useLoaded } from "../../api/loading.ts";
import { mergePatch } from "../../api/merge-patch.ts";
import { type Operation, useOperation } from "../../api/operation.ts";
import { ReadInPlace } from "../../api/reads.tsx";
import {
  errorAt,
  type FieldRules,
  RefusalNotice,
  RefusedGroup,
} from "../../api/refusal.tsx";
import {
  type Act,
  Button,
  Popover,
  TextField,
} from "../../components/index.ts";
import {
  type AttemptContext,
  contextFaults,
  ContextFields,
  contextOf,
  contextRules,
  contextValues,
  useContextShown,
} from "../../forms/attempt-context.tsx";
import { Form, useEntered } from "../../forms/form.tsx";
import {
  enteredSeconds,
  writtenSeconds,
} from "../../language/entered-number.ts";
import { useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { useToast } from "../../toast.tsx";
import { ROOM } from "./entering.ts";

/** What names the entry that is changed, and follows a change of it. */
interface ChangedEntry {
  /** The path of the entry in the API. */
  readonly path: string;
  /** What its candidate is called. */
  readonly name: string;
  readonly onSaved: () => void;
}

/** The properties of the fields of a change, which are shown once it is read. */
interface ChangeProps extends ChangedEntry {
  readonly entry: Entry;
  readonly changing: Changing<Entry>;
}

/** What sends a change of the entry at `path`, and the change that is sent. */
function useEntryChange({ path, changing, onSaved }: ChangeProps) {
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
 * The form of a change. The popover stays open as its buttons are pressed, so
 * that what was saved, or refused, is said where it was entered.
 */
function ChangeForm({
  saving,
  rules,
  onSubmit,
  others,
  children,
}: {
  readonly saving: Operation;
  readonly rules: FieldRules;
  readonly onSubmit: Act;
  /** What stands under the form. */
  readonly others?: ReactNode;
  readonly children: ReactNode;
}): ReactNode {
  const strings = useStrings();
  return (
    <div data-stays-open="">
      <Form operation={saving} rules={rules} onSubmit={onSubmit}>
        {children}
        <Button variant="primary" type="submit">
          {strings.save}
        </Button>
      </Form>
      {others}
    </div>
  );
}

/** The room of an entry, which is given, changed, or taken away. */
function RoomField(changed: ChangeProps): ReactNode {
  const { entry, name } = changed;
  const words = examinationsStrings.useStrings().examinations;
  const { saving, change } = useEntryChange(changed);
  const [room, setRoom] = useEntered(entry.room ?? "");
  const rules = { [ROOM]: words.roomRule };
  const save = (given: string | null) =>
    change({ room: given }, words.roomSaved(name));
  return (
    <ChangeForm
      saving={saving}
      rules={rules}
      onSubmit={() => save(room.trim() === "" ? null : room.trim())}
      others={
        entry.room === null ? null : (
          <Button
            variant="text"
            onPress={async () => {
              setRoom("");
              await save(null);
            }}
          >
            {words.noRoom}
          </Button>
        )
      }
    >
      <TextField
        label={words.room}
        description={words.roomDescription}
        autoComplete="off"
        value={room}
        onChange={setRoom}
        {...errorAt(saving.refusal, rules, ROOM)}
      />
    </ChangeForm>
  );
}

/** A test part or section a candidate may be given time of their own in. */
interface OutlinedUnit {
  readonly identifier: string;
  readonly title: string;
}

/** The test parts and sections of `test`, in order. */
function unitsOf(test: Test): readonly OutlinedUnit[] {
  return test.parts.flatMap((part) =>
    [part, ...part.sections].map(({ identifier, title }) => ({
      identifier,
      title: title ?? identifier,
    })),
  );
}

/** The pointer of the times of an entry in a request that changes them. */
const TIMES = "/additional_seconds";

/**
 * The time of its own that an entry is given in each of `units`, until its
 * attempt starts.
 */
function TimeFields({
  units,
  ...changed
}: ChangeProps & {
  /** The test parts and sections of the test, each by its identifier. */
  readonly units: readonly OutlinedUnit[];
}): ReactNode {
  const { entry, name } = changed;
  const words = examinationsStrings.useStrings().examinations;
  const { saving, change } = useEntryChange(changed);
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
  const rules = { [TIMES]: words.additionalTimeRule };
  const save = () => {
    const seconds = Object.entries(times)
      .filter(([, time]) => time.trim() !== "")
      .map(([unit, time]) => [unit, enteredSeconds(time)] as const);
    return change(
      {
        additional_seconds:
          seconds.length === 0 ? null : Object.fromEntries(seconds),
      },
      words.contextSaved(name),
    );
  };
  return (
    <ChangeForm saving={saving} rules={rules} onSubmit={save}>
      <fieldset className="staff-group">
        <legend>{words.additionalTime}</legend>
        <p>{words.additionalTimeDescription}</p>
        {errorAt(saving.refusal, rules, TIMES).errorMessage ===
        undefined ? null : (
          <RefusedGroup>{words.additionalTimeRule}</RefusedGroup>
        )}
        {units.map(({ identifier, title }) => (
          <TextField
            key={identifier}
            label={words.additionalTimeOf(title)}
            inputMode="numeric"
            autoComplete="off"
            value={times[identifier] ?? ""}
            onChange={(time) => setTimes({ ...times, [identifier]: time })}
          />
        ))}
      </fieldset>
    </ChangeForm>
  );
}

/**
 * What the items read of the candidate of an entry, in the place of what the
 * examination states.
 */
function ContextOfEntry(changed: ChangeProps): ReactNode {
  const { entry, name } = changed;
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { saving, change } = useEntryChange(changed);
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
    const held = contextOf(undefined, entry.context_values);
    await change(
      mergePatch(
        { context_values: contextValues(held) },
        { context_values: contextValues(context) },
      ),
      words.contextSaved(name),
    );
  };
  return (
    <ChangeForm saving={saving} rules={rules} onSubmit={save}>
      <ContextFields
        context={context}
        rules={rules}
        refusal={saving.refusal}
        onChange={setContext}
      />
    </ChangeForm>
  );
}

/**
 * The entry at `path`, which `children` changes once it is read for the tag
 * that a change is made on: a list gives none.
 */
function ReadEntry({
  children,
  ...entry
}: ChangedEntry & {
  readonly children: (read: ChangeProps) => ReactNode;
}): ReactNode {
  const loaded = useLoaded<Entry>(entry.path);
  const changing = useChanging(loaded);
  return changing.value === undefined ? (
    <RefusalNotice refusal={loaded.refusal} />
  ) : (
    children({ ...entry, entry: changing.value, changing })
  );
}

/** The times of an entry in the test at `test`, read as the entry is. */
function ReadTimes({
  test,
  ...entry
}: ChangedEntry & { readonly test: string }): ReactNode {
  const { value, refusal, retry } = useLoaded<Test>(test, { isAside: true });
  return (
    <ReadEntry {...entry}>
      {(read) =>
        value === undefined ? (
          <ReadInPlace
            isAwaited={refusal === undefined}
            refusal={refusal}
            onRetry={retry}
          />
        ) : (
          <TimeFields {...read} units={unitsOf(value)} />
        )
      }
    </ReadEntry>
  );
}

/** The buttons of `entry` that open its changes, each read as it is opened. */
export function EntryChanges({
  entry,
  test,
  isDeclared,
  ...changed
}: ChangedEntry & {
  /** The entry as the list gives it. */
  readonly entry: Entry;
  /** The path of the test in the API. */
  readonly test: string;
  /** Whether the test declares context variables. */
  readonly isDeclared: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const isContextShown = useContextShown(
    isDeclared,
    entry.context_values !== undefined,
  );
  const { name } = changed;
  return (
    <>
      <Popover label={words.room} name={words.roomOf(name)} look="text">
        <ReadEntry {...changed}>{(read) => <RoomField {...read} />}</ReadEntry>
      </Popover>
      <Popover
        label={words.additionalTime}
        name={words.additionalTimeFor(name)}
        look="text"
      >
        <ReadTimes {...changed} test={test} />
      </Popover>
      {isContextShown ? (
        <Popover
          label={words.entryContext}
          name={words.entryContextOf(name)}
          look="text"
        >
          <ReadEntry {...changed}>
            {(read) => <ContextOfEntry {...read} />}
          </ReadEntry>
        </Popover>
      ) : null}
    </>
  );
}
