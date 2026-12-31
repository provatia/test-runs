/**
 * One candidate in an examination: the scores from elsewhere that its test
 * needs of them, the parts they chose, their room, and the time of their own,
 * saved together; and the way out of the examination, which is taken back on
 * the same screen.
 */
import type {
  AddedEntries,
  AdditionalTimeOfEntry,
  CandidateRecord,
  Entry,
  ExaminationInFull,
  Scope,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useEvery } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { isStored, mergePatch } from "../../api/merge-patch.ts";
import {
  type Operation,
  type Read,
  useOperation,
} from "../../api/operation.ts";
import { ReadInPlace } from "../../api/reads.tsx";
import { errorAt, RefusalNotice } from "../../api/refusal.tsx";
import { Button, CheckboxGroup, TextField } from "../../components/index.ts";
import { saidTime } from "../../forms/access-needs/needs.ts";
import {
  Details,
  Form,
  useEntered,
  useEnteredTexts,
} from "../../forms/form.tsx";
import { numberKeys } from "../../forms/number-keys.ts";
import {
  enteredSeconds,
  writtenSeconds,
} from "../../language/entered-number.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  accessNeedsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { Link, useNavigate } from "../../navigation/routing.tsx";
import { shownAt } from "../../time/shown.ts";
import { useToast } from "../../toast.tsx";
import { ROOM, standingOf } from "./entering.ts";
import {
  calledOf,
  type CandidateNeeds,
  choiceOf,
  chosenParts,
  enteredScore,
  useScores,
} from "./needs.tsx";
import { offeredPath } from "./offered.ts";
import { type ChosenRoom, RoomField, roomIn } from "./rooms/room-field.tsx";

/** The pointer of the times of their own in a request that changes them. */
const TIMES = "/additional_seconds";

/** The pointer of the reason in a request that changes a released score. */
const REASON = "/reason";

/** The pointer at which the score `identifier` is refused. */
const scoreAt = (identifier: string) => `/outcomes/${identifier}`;

/** A score from elsewhere, as a request gives it. */
interface GivenScore {
  readonly identifier: string;
  readonly body: { readonly value: unknown; readonly reason?: string };
}

/**
 * Gives the entry of `path`, as `read` read it, each of `scores` until one is
 * refused, and resolves with whether all were taken. The answer to one names
 * no tag, so the entry is read again for the next; where a colleague has
 * changed a score between the two, the next is sent on what was read before,
 * so that the platform refuses it.
 */
async function giveScores(
  giving: Operation,
  path: string,
  read: Read,
  scores: readonly GivenScore[],
): Promise<boolean> {
  let changes = read;
  for (const [place, { identifier, body }] of scores.entries()) {
    const given = await giving.send<Entry>(
      "PUT",
      `${path}/outcomes/${encodeURIComponent(identifier)}`,
      { body, changes },
    );
    if (given === undefined) {
      return false;
    }
    if (place + 1 < scores.length) {
      const now = await giving.send<Entry>("GET", path);
      if (now === undefined) {
        return false;
      }
      if (isStored(now.value.outcomes, given.value.outcomes)) {
        changes = { ...read, tag: now.tag };
      }
    }
  }
  return true;
}

/** What the screen shows of one candidate, and changes. */
interface CandidateProps {
  /** The path of the entry in the API. */
  readonly path: string;
  readonly examination: ExaminationInFull;
  readonly needs: CandidateNeeds;
  readonly entry: Entry;
  /** What the candidate is called. */
  readonly name: string;
  readonly scopes: readonly Scope[];
}

/** The fields of a candidate, saved together. */
function CandidateForm({
  path,
  examination,
  needs,
  entry,
  name,
  scopes,
  tag,
  onSaved,
}: CandidateProps & {
  /** The entity tag that the entry was read with. */
  readonly tag: string | undefined;
  /** Reads the entry again. */
  readonly onSaved: () => Promise<void>;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const needsWords = accessNeedsStrings.useStrings();
  const language = useLanguage();
  const say = useToast();
  const saving = useOperation();
  const { written, ruleOf } = useScores();
  const list = new Intl.ListFormat(language);
  const isOpen =
    examination.state !== "closed" && scopes.includes("entries:write");
  const isUnstarted = isOpen && entry.attempt_count === 0;
  const givesScores =
    needs.scores.length > 0 && scopes.includes("results:write");
  const held = entry.outcomes ?? {};
  const [scores, setScores, changedScores] = useEnteredTexts(
    Object.fromEntries(
      needs.scores.map(({ identifier }) => [
        identifier,
        written(held[identifier]),
      ]),
    ),
  );
  const withoutBefore = needs.scores.filter(
    ({ identifier }) => held[identifier] === null,
  );
  const [without, setWithout, changedWithout] = useEntered<readonly string[]>(
    withoutBefore.map(({ identifier }) => identifier),
    () => list.format(withoutBefore.map(calledOf)),
  );
  const [reason, setReason] = useState("");
  const partsBefore = chosenParts(needs, entry, examination);
  const chosenTitles = partsBefore.map(calledOf);
  const chosenBefore = partsBefore.map(({ identifier }) => identifier);
  const [chosen, setChosen, changedParts] = useEntered<readonly string[]>(
    chosenBefore,
    () => list.format(chosenTitles),
  );
  const [room, setRoom, changedRoom] = useEntered<ChosenRoom>(
    { room: entry.room ?? "", isOther: false },
    (now) => now.room,
  );
  const seconds = entry.additional_seconds ?? {};
  const timesBefore = Object.fromEntries(
    Object.entries(seconds).map(([unit, time]) => [unit, writtenSeconds(time)]),
  );
  const [times, setTimes, changedTimes] = useEnteredTexts(timesBefore);
  const [areTimesShown, setAreTimesShown] = useState(false);
  const test = useLoaded<Test>(
    areTimesShown || (!isUnstarted && Object.keys(seconds).length > 0)
      ? offeredPath(examination.test, examination.test_version)
      : undefined,
    { isAside: true },
  );
  const heldTimes = Object.values(timesBefore);
  const record = useLoaded<CandidateRecord>(
    scopes.includes("candidates:read") && (isUnstarted || heldTimes.length > 0)
      ? `/v1/candidate-records/${entry.candidate_record}`
      : undefined,
    { isAside: true },
  );
  const timeOfNeeds =
    record.value === undefined
      ? undefined
      : saidTime(record.value.access_needs, needsWords, language);
  const ends = useEvery<AdditionalTimeOfEntry>(
    scopes.includes("candidates:read") &&
      isUnstarted &&
      examination.ends_at !== undefined
      ? `/v1/candidate-records/${entry.candidate_record}/additional-times`
      : undefined,
    { isAside: true },
  );
  const cutShortAt = ends.entries.find(
    (time) => time.entry === entry.id,
  )?.cut_short_at;
  const changed = needs.scores.filter(
    ({ identifier }) =>
      (scores[identifier] ?? "").trim() !== written(held[identifier]) ||
      without.includes(identifier) !== (held[identifier] === null),
  );
  const needsReason =
    entry.released_at !== undefined &&
    changed.some(({ identifier }) => identifier in held);
  const rules = {
    [ROOM]: room.isOther ? words.otherRoomRule : words.roomRule,
    [TIMES]: words.additionalTimeRule,
    [REASON]: words.scoreReasonRule,
    ...Object.fromEntries(
      needs.scores.map((needed) => [
        scoreAt(needed.identifier),
        ruleOf(needed),
      ]),
    ),
  };
  const save = async () => {
    const given = changed.map((needed) => ({
      identifier: needed.identifier,
      value: without.includes(needed.identifier)
        ? null
        : enteredScore(scores[needed.identifier] ?? "", needed),
    }));
    const faults = given
      .filter(({ value }) => value === undefined)
      .map(({ identifier }) => scoreAt(identifier));
    if (needsReason && reason.trim() === "") {
      faults.push(REASON);
    }
    const inRoom = roomIn(room);
    if (inRoom === undefined) {
      faults.push(ROOM);
    }
    if (faults.length > 0) {
      saving.refuse(...faults);
      return;
    }
    const own = Object.entries(times).filter(([, time]) => time.trim() !== "");
    const body = {
      ...(inRoom === entry.room ? {} : { room: inRoom }),
      ...(chosen.join() === chosenBefore.join()
        ? {}
        : { context_values: choiceOf(needs, chosen) }),
      ...(JSON.stringify(times) === JSON.stringify(timesBefore)
        ? {}
        : {
            additional_seconds: mergePatch(
              seconds,
              Object.fromEntries(
                own.map(([unit, time]) => [unit, enteredSeconds(time)]),
              ),
            ),
          }),
    };
    const read = { value: entry, tag, renew: onSaved };
    const saved =
      Object.keys(body).length === 0
        ? read
        : await saving.send("PATCH", path, {
            body,
            mediaType: "application/merge-patch+json",
            changes: read,
          });
    const why = needsReason ? { reason: reason.trim() } : {};
    const isWhole =
      saved !== undefined &&
      (await giveScores(
        saving,
        path,
        { ...read, tag: saved.tag },
        given.map(({ identifier, value }) => ({
          identifier,
          body: { value, ...why },
        })),
      ));
    if (isWhole) {
      setReason("");
      say(words.contextSaved(name));
    }
    ends.reload();
    await onSaved();
  };
  return (
    <Form operation={saving} rules={rules} onSubmit={save}>
      {needs.scores.map((needed) => {
        const { identifier } = needed;
        return givesScores ? (
          <TextField
            key={identifier}
            label={calledOf(needed)}
            description={ruleOf(needed)}
            name={identifier}
            inputMode={numberKeys(
              needed.number_type === "integer",
              needed.minimum,
            )}
            autoComplete="off"
            value={scores[identifier] ?? ""}
            onChange={(score) => {
              setScores({ ...scores, [identifier]: score });
              setWithout(without.filter((each) => each !== identifier));
            }}
            {...errorAt(
              saving.refusal,
              rules,
              scoreAt(identifier),
              changedScores[identifier],
            )}
          />
        ) : (
          <p key={identifier}>
            <span lang="">{calledOf(needed)}</span>:{" "}
            {held[identifier] === null
              ? words.goesWithout
              : written(held[identifier]) || words.noScoreYet}
          </p>
        );
      })}
      {givesScores ? (
        <CheckboxGroup
          label={words.scoreless}
          description={words.scorelessDescription}
          options={needs.scores.map((needed) => ({
            value: needed.identifier,
            label: words.noScoreOf(calledOf(needed)),
          }))}
          value={without}
          onChange={(chosenScores) => {
            setWithout(chosenScores);
            setScores({
              ...scores,
              ...Object.fromEntries(chosenScores.map((each) => [each, ""])),
            });
          }}
          {...(changedWithout === undefined
            ? {}
            : { errorMessage: changedWithout })}
        />
      ) : null}
      {needsReason ? (
        <TextField
          label={words.scoreReason}
          description={words.scoreReasonDescription}
          autoComplete="off"
          value={reason}
          onChange={setReason}
          {...errorAt(saving.refusal, rules, REASON)}
        />
      ) : null}
      {needs.parts.length === 0 ? null : isUnstarted ? (
        <CheckboxGroup
          label={words.chosenParts}
          description={words.untilStart}
          options={needs.parts.map((part) => ({
            value: part.identifier,
            label: calledOf(part),
          }))}
          value={chosen}
          onChange={setChosen}
          {...errorAt(saving.refusal, rules, "/context_values", changedParts)}
        />
      ) : (
        <p>
          {words.chosenParts}:{" "}
          {chosenTitles.length === 0
            ? words.noPartChosen
            : list.format(chosenTitles)}
        </p>
      )}
      {isOpen ? (
        <RoomField
          words={words}
          examination={examination}
          chosen={room}
          onChange={setRoom}
          {...errorAt(saving.refusal, rules, ROOM, changedRoom)}
        />
      ) : null}
      {isUnstarted ? (
        <Details
          label={words.additionalTime}
          value={
            heldTimes.length === 0 ? words.noTimeOfOwn : list.format(heldTimes)
          }
          refusal={saving.refusal}
          onOpen={() => setAreTimesShown(true)}
        >
          {test.value === undefined ? (
            <ReadInPlace
              isAwaited={test.refusal === undefined}
              refusal={test.refusal}
              onRetry={test.retry}
            />
          ) : test.value.timed_units.length === 0 ? (
            <p>{words.noTimeLimit}</p>
          ) : (
            <>
              <p>{words.additionalTimeDescription}</p>
              {test.value.timed_units.map((unit, index) => (
                <TextField
                  key={unit.identifier}
                  label={words.additionalTimeOf(calledOf(unit))}
                  autoComplete="off"
                  value={times[unit.identifier] ?? ""}
                  onChange={(time) =>
                    setTimes({ ...times, [unit.identifier]: time })
                  }
                  {...errorAt(
                    saving.refusal,
                    index === 0 ? rules : {},
                    TIMES,
                    changedTimes[unit.identifier],
                  )}
                />
              ))}
            </>
          )}
        </Details>
      ) : heldTimes.length === 0 ? null : (
        <>
          <h2>{words.additionalTime}</h2>
          {Object.entries(timesBefore).map(([identifier, time]) => (
            <p key={identifier}>
              <span lang="">
                {calledOf(
                  test.value?.timed_units.find(
                    (unit) => unit.identifier === identifier,
                  ) ?? { identifier },
                )}
              </span>
              : {time}
            </p>
          ))}
        </>
      )}
      {timeOfNeeds === undefined ? null : (
        <p>{words.timeOfNeeds(timeOfNeeds)}</p>
      )}
      {cutShortAt === undefined ? null : (
        <p>{words.endsBefore(shownAt(cutShortAt, language))}</p>
      )}
      {isOpen || givesScores ? (
        <Button variant="primary" type="submit">
          {strings.save}
        </Button>
      ) : null}
    </Form>
  );
}

/** The screen of the candidate of the entry `entry` in the examination `id`. */
export function CandidateOfExamination({
  id,
  entry: entryId,
  scopes,
}: {
  readonly id: string;
  readonly entry: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const say = useToast();
  const navigate = useNavigate();
  const acting = useOperation();
  const entries = `/v1/examinations/${id}/entries`;
  const path = `${entries}/${entryId}`;
  const examination = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const loaded = useLoaded<Entry>(path);
  /** The entry as it was before it was taken off the draft. */
  const [removed, setRemoved] = useState<Entry>();
  const list = `/examinations/${id}/candidates`;
  const parent = { to: list, title: words.entries };
  const entry = removed ?? loaded.value;
  if (examination.value === undefined || entry === undefined) {
    return (
      <UnreadPage
        title={strings.areas.candidates}
        parent={parent}
        refusal={examination.refusal ?? loaded.refusal}
      />
    );
  }
  const { state, candidate_needs: needs } = examination.value;
  const reference = entry.reference ?? entry.candidate_record;
  const name = entry.name ?? reference;
  const act = async (of: string, said: string) => {
    const done = await acting.send("POST", `${path}${of}`, { isAnew: true });
    if (done !== undefined) {
      say(said);
    }
  };
  const leave = async () => {
    if (state !== "draft") {
      await act("/withdrawal", words.withdrawn(name));
      loaded.reload();
      return;
    }
    const left = await acting.send("DELETE", path, { changes: loaded });
    if (left !== undefined) {
      say(words.removed(name));
      setRemoved(entry);
    }
  };
  /** Enters them again as they were, on the screen of their new entry. */
  const enterAgain = async (before: Entry) => {
    const added = await acting.send<AddedEntries>("POST", entries, {
      body: {
        candidate_records: [before.candidate_record],
        ...(before.room === null ? {} : { room: before.room }),
      },
    });
    if (added === undefined) {
      return;
    }
    const again = added.value.added[0]?.id;
    if (again === undefined) {
      // Somebody else has entered them since.
      say(words.entered(0));
      navigate(list);
      return;
    }
    const { context_values: values, additional_seconds: seconds } = before;
    // An entry takes the rest by changes alone, made on what was read.
    const read = await acting.send<Entry>("GET", `${entries}/${again}`);
    const renew = () => Promise.resolve();
    const changed =
      read === undefined || (values ?? seconds) === undefined
        ? read
        : await acting.send("PATCH", `${entries}/${again}`, {
            body: { context_values: values, additional_seconds: seconds },
            mediaType: "application/merge-patch+json",
            changes: { tag: read.tag, renew },
          });
    const hasScores = await giveScores(
      acting,
      `${entries}/${again}`,
      { tag: (changed ?? read)?.tag, renew },
      Object.entries(before.outcomes ?? {}).map(([identifier, value]) => ({
        identifier,
        body: { value },
      })),
    );
    say(
      changed !== undefined && hasScores
        ? words.entered(1)
        : words.enteredWithoutAll(name),
    );
    navigate(`${list}/${again}`);
  };
  const isOpen = state !== "closed" && scopes.includes("entries:write");
  const isOut = removed !== undefined || entry.state === "withdrawn";
  const mayLeave =
    state === "draft" ||
    entry.state === "absent" ||
    entry.state === "completed" ||
    entry.state === "refused" ||
    (entry.state === "admitted" && !entry.attempt_open);
  return (
    <Page
      title={name}
      parent={parent}
      lead={
        <p>
          <Link to={`/candidates/${entry.candidate_record}`}>{reference}</Link>
          {removed !== undefined
            ? `, ${words.entryStates.withdrawn}`
            : state === "draft"
              ? null
              : `, ${standingOf(entry.state, state, words)}`}
          {isOut && entry.attempt_count > 0
            ? `. ${words.finishedIsKept}`
            : null}
        </p>
      }
      actions={
        !isOpen ? undefined : isOut ? (
          <Button
            onPress={async () => {
              if (removed !== undefined) {
                await enterAgain(removed);
              } else {
                await act("/reinstatement", words.reinstated(name));
                loaded.reload();
              }
            }}
          >
            {words.reinstate}
          </Button>
        ) : mayLeave ? (
          <Button variant="text" onPress={leave}>
            {words.leave}
          </Button>
        ) : undefined
      }
    >
      <RefusalNotice
        refusal={acting.refusal}
        rules={{ precondition_failed: words.changedBeforeRemoval }}
      />
      {needs === undefined ? (
        <>
          <p>{words.needsUnread}</p>
          <Button onPress={examination.reload}>{strings.retry}</Button>
        </>
      ) : isOut ? null : (
        <CandidateForm
          path={path}
          examination={examination.value}
          needs={needs}
          entry={entry}
          name={name}
          scopes={scopes}
          tag={loaded.tag}
          onSaved={loaded.renew}
        />
      )}
    </Page>
  );
}
