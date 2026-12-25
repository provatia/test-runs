/**
 * One candidate of an examination, for the invigilator at their desk: where
 * they stand, what may be done for them, writing down what happened, and
 * everything that happened before.
 */
import type {
  EntryRecord,
  ExaminationInFull,
  ObservedEntry,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { type Operation, useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { type Act, Button, Popover } from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { headingAfter } from "../../../heading.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { useSteady } from "../../../lists/steady.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import {
  minutesSince,
  shownMinutes,
  shownRemaining,
} from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import type { Reach } from "../reach.ts";
import { Behind } from "./behind.tsx";
import { CommonEnd } from "./common-end.tsx";
import { EntryRecordSection } from "./entry-record.tsx";
import { TimeChoice, timedUnits } from "./give-time.tsx";
import { IncidentForm } from "./incident-form.tsx";
import {
  isOnBreak,
  nameOf,
  referenceOf,
  standingName,
  useObservedEntry,
} from "./observation.ts";

/** Where `entry` stands, in words. */
function Standing({ entry }: { readonly entry: ObservedEntry }): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const language = useLanguage();
  const { attempt, state, waiting_began_at: since } = entry;
  const left = attempt?.seconds_left;
  const waited = since === undefined ? 0 : minutesSince(since);
  const taken = isOnBreak(entry) ? attempt?.break : undefined;
  const standing =
    state === "waiting"
      ? waited === 0
        ? words.justCame
        : words.waits(shownMinutes(waited, language))
      : isOnBreak(entry)
        ? taken === undefined
          ? words.onBreak
          : words.onBreakFor(
              shownMinutes(minutesSince(taken.started_at), language),
            )
        : attempt?.state === "suspended"
          ? attempt.suspension_reason === "safe_exam_browser_required"
            ? words.isPausedOutsideSafeExamBrowser
            : words.isPaused
          : words.standings[standingName(entry)];
  return (
    <>
      <p>
        {[
          sentenceCase(standing, language),
          ...(attempt === undefined
            ? []
            : [
                words.answered(
                  attempt.items_responded,
                  attempt.items_presented,
                ),
              ]),
        ].join(", ")}
      </p>
      {taken?.seconds_left === undefined ? null : (
        <p>{words.breaksLeft(shownRemaining(taken.seconds_left))}</p>
      )}
      {state === "waiting" && attempt != null ? <p>{words.isMoving}</p> : null}
      {attempt === undefined ? null : attempt.remaining_times.length < 2 ? (
        <p>
          {left === undefined
            ? words.noLimit
            : words.hasLeft(shownRemaining(left))}
        </p>
      ) : (
        <ul className="staff-list">
          {attempt.remaining_times.map(({ identifier, seconds }) => (
            <li key={identifier}>
              <code>{identifier}</code> {shownRemaining(seconds)}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/**
 * What may be done for `entry`, whose path in the API is `path` and whose
 * move to another examination is at `move`.
 */
function Services({
  path,
  move,
  entry,
  scopes,
  serving,
  onDone,
}: {
  readonly path: string;
  readonly move: string;
  readonly entry: ObservedEntry;
  readonly scopes: readonly Scope[];
  readonly serving: Operation;
  readonly onDone: () => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.invigilation;
  const language = useLanguage();
  const say = useToast();
  // Pause gives its place to Resume, and Admit to what comes after.
  const [services, leaveOut] = useSteady<HTMLDivElement>();
  const { attempt } = entry;
  const name = nameOf(entry);

  const serve = async (
    operation: string,
    said: string,
    {
      body,
      undo,
      isFinal = false,
    }: {
      readonly body?: object;
      readonly undo?: Act;
      /** Whether the button pressed goes with what it does. */
      readonly isFinal?: boolean;
    } = {},
  ) => {
    const focusAfter = headingAfter();
    const done = await serving.send(
      "POST",
      `${path}/${operation}`,
      // Time adds up, so that it is given once though its answer is lost.
      body === undefined ? { isAnew: true } : { body },
    );
    if (done !== undefined) {
      say(said, undo);
      if (isFinal) {
        focusAfter();
      }
    }
    onDone();
  };
  const resume = () => serve("resumption", words.resumedOne(name));
  return (
    <div ref={services} className="staff-services" onClickCapture={leaveOut}>
      {entry.state === "waiting" && scopes.includes("admission:write") ? (
        <>
          <Button
            variant="primary"
            onPress={() =>
              serve("admission", words.admittedOne(name), { isFinal: true })
            }
          >
            {words.admit}
          </Button>
          <Button
            onPress={() =>
              serve("refusal", words.refusedOne(name), { isFinal: true })
            }
          >
            {words.refuse}
          </Button>
        </>
      ) : null}
      {attempt === undefined ||
      !scopes.includes("invigilation:write") ? null : (
        <>
          {!isOnBreak(entry) ? null : (
            <Button onPress={resume}>{words.endBreak}</Button>
          )}
          {attempt.state === "suspended" && !isOnBreak(entry) ? (
            <Button variant="primary" onPress={resume}>
              {words.resume}
            </Button>
          ) : (
            <Button
              onPress={() =>
                serve(
                  "suspension",
                  words.pausedOne(name),
                  // Resuming would not give a break back.
                  isOnBreak(entry) ? {} : { undo: resume },
                )
              }
            >
              {words.pause}
            </Button>
          )}
          {attempt.remaining_times.length === 0 ? null : (
            <Popover label={words.moreTime} isFinal>
              <TimeChoice
                label={words.moreTimeFor(name)}
                units={timedUnits([entry])}
                onGive={(body, minutes) =>
                  serve(
                    "time",
                    words.gaveOne(
                      typeof minutes === "number"
                        ? shownMinutes(minutes, language)
                        : minutes,
                      name,
                    ),
                    { body },
                  )
                }
              />
            </Popover>
          )}
          <ConfirmedButton
            label={words.end}
            confirmation={{
              title: words.endTitle(name),
              consequences: (
                <>
                  <p>{words.endConsequences}</p>
                  <p>
                    {areaStrings.moves.insteadOfEnding}{" "}
                    <Link to={move}>{areaStrings.moves.moveInstead}</Link>.
                  </p>
                </>
              ),
            }}
            onConfirm={() =>
              serve("termination", words.endedOne(name), { isFinal: true })
            }
          />
        </>
      )}
      {entry.state === "waiting" ||
      entry.state === "withdrawn" ||
      !scopes.includes("examinations:write") ? null : (
        <ActionLink to={move}>{areaStrings.moves.toAnother}</ActionLink>
      )}
    </div>
  );
}

/** The screen of the entry `entry` of the examination `id`, for `me`. */
export function InvigilatedEntry({
  id,
  entry: entryId,
  me,
}: {
  readonly id: string;
  readonly entry: string;
  readonly me: Reach;
}): ReactNode {
  const { scopes } = me;
  const areaStrings = examinationsStrings.useStrings();
  const examination = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const observation = useObservedEntry(id, entryId);
  const path = `/v1/examinations/${id}/entries/${entryId}`;
  const record = useLoaded<EntryRecord>(`${path}/record`);
  const serving = useOperation();
  const { entry } = observation;
  const parent = {
    to: `/examinations/${id}/invigilation`,
    title: areaStrings.invigilation.title,
  };
  if (entry === undefined) {
    return (
      <UnreadPage
        title={parent.title}
        parent={parent}
        refusal={observation.refusal}
      />
    );
  }
  const state = examination.value?.state;
  const reference = referenceOf(entry);
  return (
    <Page
      title={nameOf(entry)}
      parent={parent}
      lead={
        <>
          <p>
            {scopes.includes("candidates:read") ? (
              <Link to={`/candidates/${entry.candidate_record}`}>
                {reference}
              </Link>
            ) : (
              reference
            )}
          </p>
          <Standing entry={entry} />
          {examination.value === undefined ||
          state !== "published" ||
          entry.attempt === undefined ? null : (
            <CommonEnd examination={examination.value} me={me} />
          )}
        </>
      }
      actions={
        state === "published" ? (
          <Services
            path={path}
            move={`/examinations/${id}/invigilation/${entryId}/move`}
            entry={entry}
            scopes={scopes}
            serving={serving}
            onDone={() => {
              observation.reload();
              record.reload();
            }}
          />
        ) : undefined
      }
    >
      <RefusalNotice refusal={examination.refusal} />
      <Behind refusal={observation.refusal} />
      <RefusalNotice
        refusal={serving.refusal}
        rules={areaStrings.invigilation.timeRules}
        isAlone
      />
      {scopes.includes("invigilation:write") &&
      state !== undefined &&
      state !== "draft" ? (
        <IncidentForm path={path} onRecorded={record.reload} />
      ) : null}
      <EntryRecordSection loaded={record} />
    </Page>
  );
}
