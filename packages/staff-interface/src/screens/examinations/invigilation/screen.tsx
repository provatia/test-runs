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
import { type ReactNode, useMemo, useState } from "react";

import { useEvery } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import {
  type Act,
  Button,
  Highlight,
  Notice,
  Popover,
  Select,
} from "../../../components/index.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownRemaining, shownWindow } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import { partsOf } from "../named.ts";
import { QuitPassword } from "../quit-password.tsx";
import { coversWhole, type Reach } from "../reach.ts";
import { hoursOf, reportOf } from "../rooms/rooms.ts";
import { Behind } from "./behind.tsx";
import { CommonEnd } from "./common-end.tsx";
import { Everyone } from "./everyone.tsx";
import { TimeChoice } from "./give-time.tsx";
import { type Abilities, Needs, Reason } from "./needs.tsx";
import {
  areAllPaused as areEveryonePaused,
  nameOf,
  OBSERVED_AFTER_MILLISECONDS,
  type ObservedRoom,
  useObservedRoom,
} from "./observation.ts";
import { StartCodePanel } from "./start-code.tsx";
import { WrittenDown } from "./written-down.tsx";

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
  unread,
  me,
  arePhotosHeld,
  room,
  onRoomChosen,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly observed: ObservedRoom;
  /** Why the last reading of it did not succeed, if it did not. */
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
    invigilation: words,
    moves,
    quitPassword,
    report: reportWords,
    rooms: roomWords,
  } = examinationsStrings.useStrings();
  const language = useLanguage();
  const say = useToast();
  const everyone = useOperation();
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
  const { counts, waiting, suspended } = observed;
  const { writing, on_break: onBreak, suspended: paused } = counts;
  // Pausing everyone holds those on a break too, until they are resumed.
  const pausable = writing + onBreak;
  const areAllPaused = areEveryonePaused(counts);
  const needing = counts.waiting + (areAllPaused ? 0 : paused);
  const total =
    counts.waiting +
    paused +
    writing +
    onBreak +
    counts.not_started +
    counts.absent +
    counts.refused +
    counts.completed +
    counts.withdrawn;
  const needs = useMemo(() => [...suspended, ...waiting], [suspended, waiting]);

  /** Admits `shown` alone: nobody is let in whom the invigilator has not seen. */
  const admitEveryone = async (shown: readonly ObservedEntry[]) => {
    let count = 0;
    const refused: EntryRefusal[] = [];
    for (const part of partsOf(shown.map(({ id }) => id))) {
      const admitted = await everyone.send<AdmittedEvery>(
        "POST",
        `${path}/admission`,
        {
          body: { entries: part, ...(room === "" ? {} : { room }) },
          isAnew: true,
        },
      );
      if (admitted === undefined) {
        break;
      }
      count += admitted.value.admitted;
      refused.push(...admitted.value.not_admitted);
      say(words.admittedCount(count));
    }
    setLeft(refused);
    onChanged();
  };
  /** Acts on every attempt of the room chosen, or of every room. */
  const intervene = async (
    operation: "suspension" | "resumption" | "time",
    said: (count: number) => string,
    body?: object,
    undo?: Act,
  ) => {
    const within = { ...body, ...(room === "" ? {} : { room }) };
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
      say(said(done.value.changed), undo);
      setUnchanged(done.value.not_changed);
    }
    onChanged();
  };
  const resumeEveryone = () => intervene("resumption", words.resumedCount);
  const haveAllFinished =
    counts.completed > 0 && counts.completed + counts.withdrawn === total;
  const [highlighted, rest] = words.needYou(needing);
  const longest = counts.longest_remaining_seconds ?? 0;
  // Who has no assignment here is shown nobody.
  const isUnassigned = isOpen && total === 0 && examination.entries > 0;
  const [only, ...others] = examination.rooms;
  /** The room chosen, or the only one the staff member covers. */
  const inView =
    room !== ""
      ? room
      : others.length === 0 && !coversWhole(me, examination)
        ? only?.name
        : undefined;
  const hours = hoursOf(examination, inView ?? null);
  // The examination goes on elsewhere once a room of it is over.
  const isRoomOver =
    isOpen &&
    inView !== undefined &&
    Date.parse(hours.closes_at) <= Date.now() &&
    needing + pausable + paused + counts.not_started === 0;

  return (
    <Page
      title={words.title}
      heading={
        !isOpen ? (
          words.title
        ) : isUnassigned ? (
          words.nobodyYours
        ) : isRoomOver ? (
          words.allFinished
        ) : needing === 0 ? (
          areAllPaused ? (
            words.allPaused(paused)
          ) : haveAllFinished ? (
            words.allFinished
          ) : (
            words.allIsWell
          )
        ) : (
          <>
            <Highlight>{highlighted}</Highlight> {rest}
          </>
        )
      }
      parent={{ to: `/examinations/${id}`, title: examination.title }}
      lead={
        // That the room is over is said as it comes; the counts, which change
        // with every reading, are not.
        <>
          <p>
            <span role="status">
              {!isOpen
                ? words.notOpen[
                    examination.state === "draft" ? "draft" : "closed"
                  ]
                : isRoomOver
                  ? words.roomIsOver
                  : haveAllFinished
                    ? words.mayClose
                    : isUnassigned
                      ? words.askForRoom
                      : null}
            </span>
            {isOpen && !haveAllFinished && !isRoomOver && !isUnassigned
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
          ) : !isOpen || hours === examination ? null : (
            <p>
              {roomWords.startWindow(
                shownWindow(hours.opens_at, hours.closes_at, language),
              )}
            </p>
          )}
          {isOpen && !haveAllFinished && !isRoomOver ? (
            <CommonEnd examination={examination} me={me} />
          ) : null}
        </>
      }
      actions={
        abilities.isIntervening && pausable + paused > 0 ? (
          <Popover look="text" label={words.wholeRoom} isFinal>
            {pausable === 0 ? null : (
              <Button
                variant="text"
                onPress={() =>
                  intervene(
                    "suspension",
                    words.pausedCount,
                    undefined,
                    // It would let one go on who was paused, or on a break.
                    paused + onBreak === 0 ? resumeEveryone : undefined,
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
            {longest === 0 || counts.timed_units.length === 0 ? null : (
              <>
                <p>{words.timeForEveryone}</p>
                <TimeChoice
                  label={words.timeForEveryone}
                  units={counts.timed_units}
                  onGive={(body, minutes) =>
                    intervene(
                      "time",
                      (count) => words.gaveEveryone(String(minutes), count),
                      body,
                    )
                  }
                />
              </>
            )}
            {scopes.includes("examinations:write") ? (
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
      {examination.rooms.length === 0 ? null : (
        <Select
          label={words.room}
          options={[
            { value: "", label: words.everyRoom },
            ...examination.rooms.map(({ name }) => ({
              value: name,
              label: name,
            })),
          ]}
          value={room}
          onChange={onRoomChosen}
        />
      )}
      <Behind refusal={unread} />
      <RefusalNotice
        refusal={everyone.refusal}
        rules={words.timeRules}
        isAlone
        isOfRows
      />
      {unchanged.length === 0 ? null : <NotDone id={id} refusals={unchanged} />}
      {isOpen && examination.start_code_minutes !== undefined ? (
        <StartCodePanel
          id={id}
          mayRelease={scopes.includes("coordination:write")}
        />
      ) : null}
      {isOpen ? (
        <div className="staff-section">
          {areAllPaused && abilities.isIntervening ? (
            <div>
              <Button variant="primary" onPress={resumeEveryone}>
                {words.resumeEveryone(paused)}
              </Button>
            </div>
          ) : null}
          <Needs
            id={id}
            entries={needs}
            left={left}
            onServed={onChanged}
            onAdmitAll={admitEveryone}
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
      <WrittenDown id={id} isBehind={unread !== undefined} />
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
  const isHeld = examination.value?.rooms.some(({ name }) => name === chosen);
  const room = isHeld === true ? chosen : "";
  const { value, refusal, reload } = useObservedRoom(
    id,
    room === "" ? undefined : room,
  );
  if (examination.value === undefined || value === undefined) {
    return (
      <UnreadPage
        title={areaStrings.invigilation.title}
        parent={{
          to: `/examinations/${id}`,
          title: examination.value?.title ?? strings.areas.examinations,
        }}
        refusal={examination.refusal ?? refusal}
      />
    );
  }
  return (
    <Room
      examination={examination.value}
      observed={value}
      unread={refusal}
      me={me}
      arePhotosHeld={arePhotosHeld}
      room={room}
      onRoomChosen={setChosen}
      onChanged={reload}
    />
  );
}
