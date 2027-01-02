/**
 * The room in which an examination is held, as its invigilator sees it: who
 * needs them, the button for each, and a search for the rest, of every room
 * or of the one chosen. It follows the examination without a reload.
 */
import type {
  AdmittedEvery,
  Entry,
  EntryRefusal,
  ExaminationInFull,
  Intervened,
  ObservedEntry,
} from "@provatia/platform-client";
import { type ReactNode, useMemo, useRef, useState } from "react";

import { useEvery } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { type Operation, useOperation } from "../../../api/operation.ts";
import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import {
  type Act,
  Button,
  Highlight,
  Notice,
  Popover,
  Select,
} from "../../../components/index.ts";
import { byName } from "../../../language/by-name.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { currentTime } from "../../../time/current.ts";
import { shownEnd, shownRemaining, shownWindow } from "../../../time/shown.ts";
import { DAY_MILLISECONDS } from "../../../time/units.ts";
import { useToast } from "../../../toast.tsx";
import { partsOf } from "../named.ts";
import { OutagesNotice } from "../outages.tsx";
import { QuitPassword } from "../quit-password.tsx";
import { isUnassigned, type Reach } from "../reach.ts";
import { filled, hoursOf, reportOf } from "../rooms/rooms.ts";
import { Behind, UnreadObservation } from "./behind.tsx";
import { CommonEnd } from "./common-end.tsx";
import { Everyone } from "./everyone.tsx";
import { TimeChoice } from "./give-time.tsx";
import { type Abilities, Needs, Reason } from "./needs.tsx";
import {
  areAllPaused as areEveryonePaused,
  everyoneIn,
  isPausedWithOthers,
  nameOf,
  OBSERVED_AFTER_MILLISECONDS,
  type ObservedRoom,
  useObservedRoom,
} from "./observation.ts";
import { isUnreleased, StartCodePanel, useStartCode } from "./start-code.tsx";
import { useUnitNames } from "./units.ts";
import { incidentPath, WrittenDown } from "./written-down.tsx";

/** No entry left out. */
const NOBODY: readonly EntryRefusal[] = [];

/** For whom an operation on everyone was not done, `refusals`, and why. */
function NotDone({
  id,
  refusals,
}: {
  /** The examination. */
  readonly id: string;
  readonly refusals: readonly EntryRefusal[];
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  // The room is counted and not read whole, so that those who write are not
  // known by name before one of them is left out.
  const { entries } = useEvery<Entry>(`/v1/examinations/${id}/entries`, {
    isAside: true,
  });
  const names = useMemo(
    () => new Map(entries.map((entry) => [entry.id, nameOf(entry)])),
    [entries],
  );
  return (
    <Notice tone="error">
      <div>
        <p>{words.notDone}</p>
        <ul className="staff-list">
          {refusals.map((refusal) => (
            <li key={refusal.entry}>
              <Link to={`/examinations/${id}/invigilation/${refusal.entry}`}>
                {names.get(refusal.entry) ?? refusal.entry}
              </Link>
              <Reason refusal={refusal} />
            </li>
          ))}
        </ul>
      </div>
    </Notice>
  );
}

/** The room of `examination`, as `observed` was read last. */
function Room({
  examination,
  observed,
  isAwaited,
  unread,
  me,
  arePhotosHeld,
  room,
  onRoomChosen,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly observed: ObservedRoom;
  /** Whether that is another room, since the one chosen is not read yet. */
  readonly isAwaited: boolean;
  /** Why the last reading of the one chosen did not succeed, if so. */
  readonly unread: Refusal | undefined;
  readonly me: Reach;
  /** Whether the organisation holds its candidates' photos. */
  readonly arePhotosHeld: boolean;
  /** The room whose entries alone are shown, or `""` for every room. */
  readonly room: string;
  readonly onRoomChosen: (room: string) => void;
  readonly onChanged: () => void;
}): ReactNode {
  const {
    incidents,
    invigilation: words,
    moves,
    quitPassword,
    report: reportWords,
    rooms: roomWords,
  } = examinationsStrings.useStrings();
  const language = useLanguage();
  const say = useToast();
  const everyone = useOperation();
  const admissions = useOperation({ isOfRows: true });
  /** Settles once every admission of several has. */
  const admitted = useRef<Promise<unknown>>(Promise.resolve());
  const [left, setLeft] = useState(NOBODY);
  const [unchanged, setUnchanged] = useState(NOBODY);
  const { id } = examination;
  const { scopes } = me;
  const path = `/v1/examinations/${id}`;
  const isOpen = examination.state === "published";
  const abilities: Abilities = {
    isAdmitting: isOpen && scopes.includes("admission:write"),
    isIntervening: isOpen && scopes.includes("invigilation:write"),
    // Who waits does so in the window, from when a photo is shown.
    isShowingPhotos:
      isOpen && arePhotosHeld && scopes.includes("admission:write"),
  };
  const { counts, waiting, suspended, cutOff, withoutEngine } = observed;
  const {
    writing,
    on_break: onBreak,
    cut_off: unheard,
    awaiting_engine: held,
    suspended: paused,
    not_started: notStarted,
    still_to_come: toCome,
    may_start_again: again,
    may_cancel_result: choosing,
    examination_suspended: isPaused,
  } = counts;
  const unitName = useUnitNames(examination, counts.timed_units.length > 1);
  // Pausing everyone holds those on a break too, until they are resumed.
  const pausable = writing + onBreak + unheard + held;
  const areAllPaused = areEveryonePaused(counts);
  const needing = counts.waiting + unheard + held + (areAllPaused ? 0 : paused);
  const total = everyoneIn(counts) - counts.withdrawn;
  const needs = useMemo(
    () => [
      ...cutOff,
      ...withoutEngine,
      // They are resumed together.
      ...(areAllPaused ? [] : suspended),
      ...waiting,
    ],
    [cutOff, withoutEngine, areAllPaused, suspended, waiting],
  );
  const known = [...suspended, ...waiting];
  /**
   * Whether anybody is paused with others: whoever is paused alone then stays
   * so, also where a colleague has resumed everyone since.
   */
  const isAnyWithOthers = isPaused || known.some(isPausedWithOthers);
  const asksForCode = isOpen && examination.start_code_minutes !== undefined;
  const startCode = useStartCode(id, asksForCode);
  const mayRelease = scopes.includes("coordination:write");
  /** Whether nothing but the start code keeps those admitted from writing. */
  const isCodeAwaited =
    notStarted > 0 && needing === 0 && !isPaused && isUnreleased(startCode);
  /** Whether anybody waits, may be paused, or is paused, and the whole is. */
  const standing = [counts.waiting, pausable, paused, isPaused]
    .map(Boolean)
    .join();
  /** What that was as something was last done for everyone. */
  const [servedAt, setServedAt] = useState(standing);

  /** As `admit`, which what is done for everyone after it may wait for. */
  const admitting =
    (admit: Act<[shown: readonly ObservedEntry[]]>) =>
    (shown: readonly ObservedEntry[]) => {
      const done = admit(shown);
      admitted.current = Promise.all([admitted.current, done]);
      return done;
    };
  /** Admits `shown` alone: nobody is let in whom the invigilator has not seen. */
  const admitEveryone = admitting(async (shown) => {
    setServedAt(standing);
    let count = 0;
    const refused: EntryRefusal[] = [];
    for (const part of partsOf(shown.map(({ id }) => id))) {
      const done = await admissions.send<AdmittedEvery>(
        "POST",
        `${path}/admission`,
        {
          body: { entries: part },
          isAnew: true,
        },
      );
      if (done === undefined) {
        break;
      }
      count += done.value.admitted;
      refused.push(...done.value.not_admitted);
      say(words.admittedCount(count));
    }
    setLeft(refused);
    onChanged();
  });
  /**
   * Has `operation` do `act` for each of `shown` by a request of its own, and
   * returns for how many it was done, and whom it was refused for.
   */
  const doForEach = async (
    operation: Operation,
    act: "admission" | "resumption",
    shown: readonly ObservedEntry[],
  ) => {
    setServedAt(standing);
    let count = 0;
    const refused: EntryRefusal[] = [];
    for (const { id: entry } of shown) {
      const answer = await operation.answerTo(
        "POST",
        `${path}/entries/${entry}/${act}`,
        { isAnew: true },
      );
      if (answer?.ok === true) {
        count += 1;
      } else if (answer?.status === 409 && answer.problem !== undefined) {
        const { code: reason, detail } = answer.problem;
        refused.push({ entry, reason, detail });
        // No notice says so: whoever still waits has the reason in their row.
        operation.refuse();
      } else {
        break;
      }
    }
    return { count, refused };
  };
  /**
   * Admits `shown`, who come back to a paused attempt, each by itself, since
   * that takes the attempt from the computer it was on.
   */
  const admitPaused = admitting(async (shown) => {
    const { count, refused } = await doForEach(admissions, "admission", shown);
    if (count > 0) {
      say(words.admittedCount(count));
    }
    setLeft(refused);
    onChanged();
  });
  /** Acts on every attempt of the room `of`, or `""` for every room. */
  const intervene = async (
    operation: "suspension" | "resumption" | "time",
    said: (done: Intervened) => string,
    {
      body,
      undo,
      of = room,
    }: {
      readonly body?: object;
      readonly undo?: Act | undefined;
      readonly of?: string;
    } = {},
  ) => {
    setServedAt(standing);
    const within = { ...body, ...(of === "" ? {} : { room: of }) };
    const done = await everyone.send<Intervened>(
      "POST",
      `${path}/${operation}`,
      {
        ...(Object.keys(within).length === 0 ? {} : { body: within }),
        // Time adds up, so that it is given once though its answer is lost.
        isAnew: operation !== "time",
      },
    );
    if (done !== undefined) {
      say(said(done.value), done.value.changed > 0 ? undo : undefined);
      setUnchanged(done.value.not_changed);
    }
    onChanged();
  };
  const covers = examination.covers_every_entry;
  /**
   * Resumes everyone in `of`, those too whose admission is under way, but, where
   * it `leaves` them, whoever is paused alone. Where each is paused alone, it
   * resumes those shown: nobody goes on whom a colleague has paused since.
   */
  const resumeEveryone = async (of = room, leaves = isAnyWithOthers) => {
    await admitted.current;
    // Only a resumption of everyone gives back a break that a pause took over.
    if (!leaves && known.every(({ attempt }) => attempt?.break_held !== true)) {
      const shown = known.filter(
        ({ attempt }) =>
          attempt?.state === "suspended" &&
          attempt.suspension_reason !== "break",
      );
      // One refused was resumed by a colleague, or has ended.
      const { count } = await doForEach(everyone, "resumption", shown);
      if (count > 0) {
        say(words.resumedCount(count, 0));
      }
      onChanged();
      return;
    }
    const isOfWhole = isPaused && covers && of === "";
    await intervene(
      "resumption",
      ({
        changed,
        on_break: onBreak,
        still_suspended: still,
        closes_at: closes,
      }) =>
        [
          ...(isOfWhole
            ? [
                words.wholeResumed(
                  closes === undefined ? undefined : shownEnd(closes, language),
                ),
              ]
            : []),
          ...(isOfWhole && changed === 0
            ? []
            : [words.resumedCount(changed, onBreak)]),
          ...(still === 0 ? [] : [words.stillPaused(still)]),
        ].join(" "),
      { of, ...(leaves ? { body: { leave_narrower: true } } : {}) },
    );
  };
  /** What was done though its answer was lost is not to be tried again. */
  const refusalOf = ({ refusal }: Operation) =>
    refusal?.status === 0 && standing !== servedAt ? null : (
      <RefusalNotice
        refusal={refusal}
        rules={words.timeRules}
        isAlone
        isOfRows
      />
    );
  /** Whether they may end a pause of the whole examination. */
  const mayResumeWhole = abilities.isIntervening && covers;
  const haveAllFinished = counts.completed > 0 && counts.completed === total;
  const longest = counts.longest_remaining_seconds ?? 0;
  const isNobodyShown = isOpen && total === 0;
  const rooms = filled(examination);
  const [only, ...others] = rooms;
  /** The room chosen, or the only one the staff member covers. */
  const inView =
    room !== ""
      ? room
      : others.length === 0 && !covers
        ? only?.name
        : undefined;
  /** Whether every entry of the examination is in view. */
  const isWhole = covers && room === "";
  const hours = hoursOf(examination, inView ?? null);
  // The examination goes on elsewhere once a room of it is over.
  const isRoomOver =
    isOpen &&
    !isPaused &&
    inView !== undefined &&
    Date.parse(hours.closes_at) <= currentTime() &&
    needing + pausable + paused + notStarted === 0;
  const mayStart = counts.waiting + notStarted + toCome > 0;
  /** Whether the pause moves the end of admission for anybody. */
  const isEndMoved =
    isPaused &&
    (mayStart || again > 0) &&
    Date.parse(hours.closes_at) < currentTime() + DAY_MILLISECONDS;
  /** Who needs the invigilator, or else how the room stands, if it is known. */
  const heading = (): ReactNode => {
    if (!isOpen || isAwaited) {
      return words.title;
    }
    if (isNobodyShown) {
      return covers ? words.nobodyTakesIt : words.nobodyYours;
    }
    const needed =
      needing > 0
        ? words.needYou(needing)
        : isCodeAwaited && mayRelease
          ? words.startCode.awaitedBy(notStarted)
          : undefined;
    if (needed !== undefined) {
      const [highlighted, rest] = needed;
      return (
        <>
          <Highlight>{highlighted}</Highlight> {rest}
        </>
      );
    }
    if (unread !== undefined) {
      return words.notUpToDate;
    }
    if (isCodeAwaited) {
      return words.startCode.notReleased;
    }
    if (areAllPaused) {
      return words.allPaused(paused);
    }
    if (isRoomOver || haveAllFinished) {
      return isWhole ? words.allFinished : words.allHereFinished;
    }
    if (isPaused) {
      return words.wholePaused;
    }
    if (toCome > 0) {
      return words.stillToCome(toCome);
    }
    return notStarted > 0 ? words.notStarted(notStarted) : words.allIsWell;
  };
  const parent = { to: `/examinations/${id}`, title: examination.title };
  const choice =
    rooms.length < 2 ? null : (
      <Select
        label={words.room}
        options={[
          { value: "", label: words.everyRoom },
          ...byName(rooms, ({ name }) => name, language).map(({ name }) => ({
            value: name,
            label: name,
          })),
        ]}
        value={room}
        onChange={onRoomChosen}
      />
    );

  if (isAwaited && unread !== undefined) {
    return (
      <Page title={words.title} parent={parent}>
        {choice}
        <Behind refusal={unread} />
      </Page>
    );
  }
  return (
    <Page
      title={words.title}
      heading={heading()}
      parent={parent}
      lead={
        // That the room is over is said as it comes; the counts, which change
        // with every reading, are not.
        <>
          {choice === null && inView !== undefined ? <p>{inView}</p> : null}
          <p>
            <span role="status">
              {!isOpen
                ? words.notOpen[
                    examination.state === "draft" ? "draft" : "closed"
                  ]
                : isRoomOver
                  ? words.roomIsOver
                  : haveAllFinished
                    ? again > 0
                      ? words.mayStartAgain(
                          again,
                          shownEnd(hours.closes_at, language),
                        )
                      : !isWhole
                        ? null
                        : choosing > 0
                          ? words.mayStillChoose(
                              choosing,
                              shownEnd(hours.closes_at, language),
                            )
                          : words.mayClose
                    : isUnassigned(me, examination)
                      ? words.askForRoom
                      : null}
            </span>
            {isOpen && !haveAllFinished && !isRoomOver && !isNobodyShown
              ? `${words.writingCount(writing, total)}${
                  longest === 0
                    ? ""
                    : ` ${words.longest(shownRemaining(longest))}`
                }`
              : null}
          </p>
          {isRoomOver ? (
            <ActionLink to={`/examinations/${id}${reportOf(inView)}`}>
              {reportWords.heading(inView)}
            </ActionLink>
          ) : !isOpen ? null : hours !== examination ? (
            <p>
              {roomWords.startWindow(
                shownWindow(hours.opens_at, hours.closes_at, language),
              )}
            </p>
          ) : mayStart ? (
            <p>{words.startUntil(shownEnd(hours.closes_at, language))}</p>
          ) : null}
          {isOpen && isEndMoved ? <p>{words.startMoves}</p> : null}
          {isOpen && !haveAllFinished && !isRoomOver ? (
            <CommonEnd
              examination={examination}
              cuts={counts.cut_short}
              me={me}
            />
          ) : null}
        </>
      }
      actions={
        abilities.isIntervening && !isAwaited && pausable + paused > 0 ? (
          <Popover look="text" label={words.wholeRoom} isFinal>
            {pausable === 0 ? null : (
              <Button
                variant="text"
                onPress={() =>
                  intervene(
                    "suspension",
                    ({ changed }) =>
                      `${words.pausedCount(changed)}${
                        // Who is admitted starts while other rooms go on.
                        isWhole || isPaused || notStarted === 0
                          ? ""
                          : ` ${words.mayStillStart(notStarted)}`
                      }`,
                    {
                      // It would let those go on who were paused with others
                      // before, and end a pause of the examination.
                      undo: isAnyWithOthers
                        ? undefined
                        : () => resumeEveryone(room, true),
                    },
                  )
                }
              >
                {words.pauseEveryone(pausable)}
              </Button>
            )}
            {paused === 0 ? null : (
              <Button variant="text" onPress={resumeEveryone}>
                {words.resumeEveryone(paused)}
              </Button>
            )}
            {counts.timed_units.length === 0 ? null : (
              <>
                <p>
                  {words.timeForEveryone}. {words.timeReaches}
                </p>
                <TimeChoice
                  label={words.timeForEveryone}
                  units={counts.timed_units}
                  unitName={unitName}
                  onGive={(body, time) =>
                    intervene(
                      "time",
                      ({ changed }) => words.gaveEveryone(time, changed),
                      { body },
                    )
                  }
                />
              </>
            )}
            <ActionLink variant="text" to={incidentPath(id, room)}>
              {incidents.recordHeading}
            </ActionLink>
            {scopes.includes("entries:write") ? (
              <ActionLink
                to={`/examinations/${id}/invigilation/move${
                  room === ""
                    ? ""
                    : `?${new URLSearchParams({ room }).toString()}`
                }`}
              >
                {moves.severalToAnother}
              </ActionLink>
            ) : null}
          </Popover>
        ) : undefined
      }
    >
      {choice}
      <Behind refusal={unread} />
      <OutagesNotice examination={examination} />
      {refusalOf(everyone)}
      {refusalOf(admissions)}
      {unchanged.length === 0 ? null : <NotDone id={id} refusals={unchanged} />}
      {isOpen && isPaused ? (
        <Notice>
          <p>{words.nobodyStarts}</p>
          {mayResumeWhole ? (
            <Button variant="primary" onPress={() => resumeEveryone("")}>
              {words.resumeWhole}
            </Button>
          ) : (
            <p>{words.whoResumesWhole}</p>
          )}
        </Notice>
      ) : null}
      {asksForCode ? (
        <StartCodePanel
          id={id}
          read={startCode}
          mayRelease={mayRelease}
          isAwaited={isCodeAwaited}
        />
      ) : null}
      {isOpen ? (
        <div className="staff-section" inert={isAwaited}>
          {areAllPaused && abilities.isIntervening ? (
            <div className="staff-actions">
              {isPaused && mayResumeWhole ? null : (
                <Button variant="primary" onPress={resumeEveryone}>
                  {words.resumeEveryone(paused)}
                </Button>
              )}
              <ActionLink to={incidentPath(id, room)}>
                {incidents.recordHeading}
              </ActionLink>
            </div>
          ) : null}
          <Needs
            // Who waits in another room has not just come.
            key={observed.room ?? ""}
            id={id}
            entries={needs}
            left={left}
            onServed={onChanged}
            onAdmitAll={admitEveryone}
            onAdmitPaused={admitPaused}
            {...abilities}
          />
        </div>
      ) : null}
      <Everyone
        id={id}
        room={room === "" ? undefined : room}
        counts={counts}
        isBehind={unread !== undefined}
      />
      {examination.safe_exam_browser &&
      scopes.includes("invigilation:write") ? (
        <section className="staff-section" aria-labelledby="quit-password">
          <h2 id="quit-password">{quitPassword.title}</h2>
          <QuitPassword id={id} />
        </section>
      ) : null}
      <WrittenDown
        id={id}
        isBehind={unread !== undefined}
        record={
          examination.state !== "draft" &&
          scopes.includes("invigilation:write") &&
          !isUnassigned(me, examination)
            ? incidentPath(id, room)
            : undefined
        }
      />
    </Page>
  );
}

/**
 * The room chosen of the examination `id`, `""` for every one, which the tab
 * keeps: an invigilator who looks at a candidate, or loads the page again,
 * comes back to their room, and acts on no other by mistake.
 */
function useRoomChosen(id: string): readonly [string, (room: string) => void] {
  const key = `provatia-room ${id}`;
  const [room, setRoom] = useState(() => {
    try {
      return sessionStorage.getItem(key) ?? "";
    } catch {
      // A browser that keeps nothing for the page starts with every room.
      return "";
    }
  });
  return [
    room,
    (chosen) => {
      setRoom(chosen);
      try {
        sessionStorage.setItem(key, chosen);
      } catch {
        // It is chosen as long as the screen is shown.
      }
    },
  ];
}

/**
 * The room of the examination `id`, for `me`, in an organisation that holds
 * its candidates' photos where `arePhotosHeld`.
 */
export function Invigilation({
  id,
  me,
  arePhotosHeld,
}: {
  readonly id: string;
  readonly me: Reach;
  readonly arePhotosHeld: boolean;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const examination = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`, {
    followedAfter: OBSERVED_AFTER_MILLISECONDS,
  });
  const [chosen, setChosen] = useRoomChosen(id);
  // A room that no entry is in any more is not one to choose.
  const isGone =
    examination.value !== undefined &&
    filled(examination.value).every(({ name }) => name !== chosen);
  const room = isGone ? "" : chosen;
  const observed = useObservedRoom(id, room === "" ? undefined : room);
  if (examination.value === undefined || observed.value === undefined) {
    return (
      <UnreadObservation
        title={areaStrings.invigilation.title}
        parent={{
          to: `/examinations/${id}`,
          title: examination.value?.title ?? strings.areas.examinations,
        }}
        refusal={examination.refusal ?? observed.refusal}
      />
    );
  }
  return (
    <Room
      examination={examination.value}
      observed={observed.value}
      isAwaited={observed.isEarlier}
      unread={observed.refusal}
      me={me}
      arePhotosHeld={arePhotosHeld}
      room={room}
      onRoomChosen={setChosen}
      onChanged={observed.reload}
    />
  );
}
