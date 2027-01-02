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
import { type ReactNode, useEffect, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { type Operation, useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { type Act, Button, Popover } from "../../../components/index.ts";
import { headingAfter } from "../../../heading.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { useSteady } from "../../../lists/steady.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import {
  minutesSince,
  shownClock,
  shownMinutes,
  shownRemaining,
} from "../../../time/shown.ts";
import { useStableCallback } from "../../../stable-callback.ts";
import { endOffer, useToast } from "../../../toast.tsx";
import type { Reach } from "../reach.ts";
import { Behind, UnreadObservation } from "./behind.tsx";
import { CommonEnd } from "./common-end.tsx";
import { EndingButton } from "./ending.tsx";
import { EntryRecordSection } from "./entry-record.tsx";
import { TimeChoice } from "./give-time.tsx";
import { IncidentForm } from "./incident-form.tsx";
import {
  cutOffSince,
  isOnBreak,
  isPausedWithOthers,
  minutesWithoutEngine,
  nameOf,
  OBSERVED_AFTER_MILLISECONDS,
  referenceOf,
  standingName,
} from "./observation.ts";
import { usePausedWords } from "./paused.ts";
import { useUnitNames } from "./units.ts";

/** What says that resuming the entry ends the break of its candidate. */
const WARNING = "ends-break";

/** Where `entry` stands, in words. */
function Standing({
  entry,
  unitName,
}: {
  readonly entry: ObservedEntry;
  readonly unitName: (identifier: string) => string;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const language = useLanguage();
  const paused = usePausedWords();
  const { attempt, state, waiting_began_at: since } = entry;
  const left = attempt?.seconds_left;
  const waited = since === undefined ? 0 : minutesSince(since);
  const taken = isOnBreak(entry) ? attempt?.break : undefined;
  const withoutEngine = minutesWithoutEngine(entry);
  const unheardSince = cutOffSince(entry);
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
            : paused(entry)
          : unheardSince !== undefined
            ? words.isCutOff(shownClock(unheardSince, language))
            : withoutEngine === undefined
              ? words.standings[standingName(entry)]
              : words.awaitsEngine(shownMinutes(withoutEngine, language));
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
      {attempt?.break_held === true ? (
        <p id={WARNING}>{words.breakHeld}</p>
      ) : null}
      {unheardSince === undefined ? null : <p>{words.cutOffHelp}</p>}
      {withoutEngine === undefined ? null : <p>{words.engineFails}</p>}
      {state === "waiting" && attempt !== undefined ? (
        <p>{words.isMoving}</p>
      ) : null}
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
              <span lang="">{unitName(identifier)}</span>{" "}
              {shownRemaining(seconds)}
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
  unitName,
  scopes,
  serving,
  onServe,
  onDone,
}: {
  readonly path: string;
  readonly move: string;
  readonly entry: ObservedEntry;
  readonly unitName: (identifier: string) => string;
  readonly scopes: readonly Scope[];
  readonly serving: Operation;
  readonly onServe: () => void;
  readonly onDone: () => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.invigilation;
  const say = useToast();
  // Pause gives its place to Resume, and Admit to what comes after.
  const [services, leaveOut] = useSteady<HTMLDivElement>();
  const { attempt } = entry;
  const name = nameOf(entry);
  const isHeld = attempt?.state === "suspended" && !isOnBreak(entry);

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
    onServe();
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
  // The break may have begun after the page was last read, before the pause.
  const takeBack = useStableCallback(() =>
    attempt?.break_held === true ? say(words.breakHeld) : resume(),
  );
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
          {/* One button that says the other, so that it keeps the focus. */}
          {isHeld ? (
            <Button
              // Who waits at another computer is admitted to it first.
              variant={entry.state === "waiting" ? "secondary" : "primary"}
              describedBy={attempt.break_held ? WARNING : undefined}
              onPress={resume}
            >
              {words.resume}
            </Button>
          ) : (
            <Button
              onPress={() =>
                serve(
                  "suspension",
                  words.pausedOne(name),
                  // Resuming one candidate ends their break.
                  isOnBreak(entry) ? {} : { undo: takeBack },
                )
              }
            >
              {words.pause}
            </Button>
          )}
          {isHeld && isPausedWithOthers(entry) ? (
            <Button onPress={() => serve("suspension", words.keptPaused(name))}>
              {words.keepPaused}
            </Button>
          ) : null}
          {attempt.remaining_times.length === 0 ? null : (
            <Popover label={words.moreTime} isFinal>
              <TimeChoice
                label={words.moreTimeFor(name)}
                units={attempt.remaining_times.map(
                  ({ identifier }) => identifier,
                )}
                unitName={unitName}
                onGive={(body, time) =>
                  serve("time", words.gaveOne(time, name), { body })
                }
              />
            </Popover>
          )}
          <EndingButton
            path={path}
            move={move}
            entry={entry}
            onEnded={onDone}
          />
        </>
      )}
      {entry.state === "waiting" ||
      entry.state === "withdrawn" ||
      !scopes.includes("entries:write") ? null : (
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
  const path = `/v1/examinations/${id}/entries/${entryId}`;
  const observation = useLoaded<ObservedEntry>(`${path}/observation`, {
    followedAfter: OBSERVED_AFTER_MILLISECONDS,
  });
  const record = useLoaded<EntryRecord>(`${path}/record`);
  const serving = useOperation();
  const entry = observation.value;
  const isTaking = entry?.attempt !== undefined;
  useEffect(() => {
    // Nobody is resumed whose attempt is over.
    if (!isTaking) {
      endOffer();
    }
  }, [isTaking]);
  const standing = `${entry?.state ?? ""} ${entry?.attempt?.state ?? ""}`;
  /** Where the entry stood as something was last done for it. */
  const [servedAt, setServedAt] = useState(standing);
  const unitName = useUnitNames(
    examination.value,
    (entry?.attempt?.remaining_times.length ?? 0) > 1 ||
      record.value?.happenings.some(({ unit }) => unit !== undefined) === true,
  );
  const parent = {
    to: `/examinations/${id}/invigilation`,
    title: areaStrings.invigilation.title,
  };
  if (entry === undefined) {
    return (
      <UnreadObservation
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
          <Standing entry={entry} unitName={unitName} />
          {examination.value === undefined ||
          state !== "published" ||
          entry.attempt === undefined ? null : (
            <CommonEnd
              examination={examination.value}
              cuts={entry.attempt.cut_short ? nameOf(entry) : 0}
              me={me}
            />
          )}
        </>
      }
      actions={
        state === "published" ? (
          <Services
            path={path}
            move={`/examinations/${id}/invigilation/${entryId}/move`}
            entry={entry}
            unitName={unitName}
            scopes={scopes}
            serving={serving}
            onServe={() => setServedAt(standing)}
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
      {/* What was done though its answer was lost is not to be tried again. */}
      {serving.refusal?.status === 0 && standing !== servedAt ? null : (
        <RefusalNotice
          refusal={serving.refusal}
          rules={areaStrings.invigilation.timeRules}
          isAlone
        />
      )}
      {scopes.includes("invigilation:write") &&
      state !== undefined &&
      state !== "draft" ? (
        <section className="staff-section">
          <h2>{areaStrings.incidents.recordHeading}</h2>
          <IncidentForm path={path} onRecorded={record.reload} />
        </section>
      ) : null}
      <EntryRecordSection loaded={record} unitName={unitName} />
    </Page>
  );
}
