/**
 * Moving candidates whose attempt is open to another examination at once, as
 * those of a room who cannot go on. Each is moved by a request of their own,
 * and their new access codes are shown once every one is answered.
 */
import type {
  Entry,
  ExaminationInFull,
  LeftOut,
  Me,
  MovedEntry,
  ObservedEntry,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useEvery } from "../../../api/lists.ts";
import { useOperation } from "../../../api/operation.ts";
import { Button, Notice } from "../../../components/index.ts";
import { focusHeading } from "../../../heading.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { Link, useQuery } from "../../../navigation/routing.tsx";
import { shownClock, shownDay, shownRemaining } from "../../../time/shown.ts";
import { ChosenCandidates } from "../chosen-candidates.tsx";
import { LeftBehindNotice } from "../left-out.tsx";
import { NewCodes } from "../new-codes.tsx";
import { Appointment, type Move, MoveForm } from "./move.tsx";
import { cutOffSince, isOnBreak, nameOf, standingPath } from "./observation.ts";
import { usePausedWords } from "./paused.ts";
import { Unsaved } from "./unsaved.tsx";

/**
 * What moving a candidate came to: their entry in `to` and what it lacks of
 * the one they left, or why there is none.
 */
type Outcome =
  | {
      readonly to: ExaminationInFull;
      readonly added: Entry;
      readonly leftOut: readonly LeftOut[];
    }
  | { readonly why: string };

/** The refusals that concern one candidate alone, so that the next is moved. */
const OF_ONE = ["entry_exists", "entry_moved", "entry_waiting"] as const;

/**
 * The move of candidates of the examination `id`, of the room that the
 * address names or of every room, by `me`.
 */
export function MoveCandidatesScreen({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Me;
}): ReactNode {
  const { problems } = useStrings();
  const { moves: words, invigilation } = examinationsStrings.useStrings();
  const language = useLanguage();
  const pausedWords = usePausedWords();
  const room = useQuery().get("room") ?? undefined;
  const paused = useEvery<ObservedEntry>(standingPath(id, "suspended", room));
  const onBreak = useEvery<ObservedEntry>(standingPath(id, "on_break", room));
  const cutOff = useEvery<ObservedEntry>(standingPath(id, "cut_off", room));
  const withoutEngine = useEvery<ObservedEntry>(
    standingPath(id, "awaiting_engine", room),
  );
  const writing = useEvery<ObservedEntry>(standingPath(id, "writing", room));
  const waiting = useEvery<ObservedEntry>(standingPath(id, "waiting", room));
  const moving = useOperation();
  /** The entries chosen: those paused until others are. */
  const [ticked, setTicked] = useState<readonly string[]>();
  /** What moving came to so far, by the entry left. */
  const [outcomes, setOutcomes] = useState<ReadonlyMap<string, Outcome>>(
    new Map(),
  );
  const [isMoving, setIsMoving] = useState(false);
  /** Where they were moved, once every one is answered. */
  const [moved, setMoved] = useState<{
    readonly to: ExaminationInFull;
    readonly room: string | undefined;
  }>();
  const parent = {
    to: `/examinations/${id}/invigilation`,
    title: invigilation.title,
  };
  const lists = [paused, onBreak, cutOff, withoutEngine, writing, waiting];
  const unread = lists.find(({ refusal }) => refusal !== undefined);
  if (unread !== undefined || lists.some(({ isRead }) => !isRead)) {
    return (
      <UnreadPage
        title={words.title}
        parent={parent}
        refusal={unread?.refusal}
      />
    );
  }
  // Whoever is paused between two readings is in both lists.
  const open = [
    ...new Map(
      [paused, onBreak, cutOff, withoutEngine, writing].flatMap(({ entries }) =>
        entries.map((entry) => [entry.id, entry]),
      ),
    ).values(),
  ];

  const all = [...outcomes.values()];
  const left = open.flatMap((entry) => {
    const outcome = outcomes.get(entry.id);
    return outcome !== undefined && "why" in outcome
      ? [{ id: entry.id, name: nameOf(entry), why: outcome.why }]
      : [];
  });
  const notMoved =
    left.length === 0 ? null : (
      <Notice tone="error">
        <div>
          <p>{words.notMoved(left.length)}</p>
          <ul className="staff-list">
            {left.map(({ id: entry, name, why }) => (
              <li key={entry}>
                {name}: {why}
              </li>
            ))}
          </ul>
        </div>
      </Notice>
    );

  if (moved !== undefined) {
    const { to } = moved;
    const there = all.flatMap((outcome) =>
      "added" in outcome && outcome.to.id === to.id ? [outcome] : [],
    );
    const elsewhere = open.flatMap((entry) => {
      const outcome = outcomes.get(entry.id);
      return outcome !== undefined &&
        "added" in outcome &&
        outcome.to.id !== to.id
        ? [{ entry, to: outcome.to }]
        : [];
    });
    const added = there.map((outcome) => outcome.added);
    // The code of one alone is shown without a name.
    const [only] = added.length === 1 ? added : [];
    const named = open.find(
      (entry) => entry.candidate_record === only?.candidate_record,
    );
    return (
      <Page
        title={
          named === undefined
            ? words.movedCount(added.length, to.title)
            : words.moved(nameOf(named), to.title)
        }
        parent={parent}
        lead={<Appointment examination={to} room={moved.room} />}
      >
        {notMoved}
        {elsewhere.length === 0 ? null : (
          <ul className="staff-list">
            {elsewhere.map(({ entry, to: { id: other, title } }) => (
              <li key={entry.id}>
                <Link to={`/examinations/${other}/access-codes`}>
                  {words.moved(nameOf(entry), title)}
                </Link>
              </li>
            ))}
          </ul>
        )}
        <LeftBehindNotice
          leftOut={there.flatMap((outcome) => outcome.leftOut)}
          title={to.title}
          from={id}
        />
        <NewCodes examination={to} added={added} known={open} me={me}>
          <p>{added.length === 1 ? words.formerCode : words.formerCodes}</p>
        </NewCodes>
      </Page>
    );
  }

  const here = open.filter((entry) => !outcomes.has(entry.id));
  const ids = ticked ?? paused.entries.map((entry) => entry.id);
  const chosen = here.filter((entry) => ids.includes(entry.id));
  // Whoever opened the test in another browser is admitted to it first.
  const toAdmit = waiting.entries.filter((entry) => entry.attempt).length;

  /** Moves `entry` as `move` says, or gives nothing where all are to wait. */
  const moveOne = async (
    entry: ObservedEntry,
    to: ExaminationInFull,
    move: Move,
  ): Promise<Outcome | undefined> => {
    const answer = await moving.answerTo<MovedEntry>(
      "POST",
      `/v1/examinations/${id}/entries/${entry.id}/move`,
      // As the list shows them, so that whoever has ended it since stays.
      { body: { ...move, attempt: entry.attempt?.id, attempt_open: true } },
    );
    if (answer?.ok === true) {
      const { added, left_out: leftOut } = answer.value;
      return { to, added, leftOut };
    }
    const code = answer?.problem?.code;
    if (code === "attempt_changed") {
      return { why: words.hasEnded };
    }
    const own = OF_ONE.find((each) => each === code);
    return own && { why: problems[own] };
  };

  const moveChosen = async (to: ExaminationInFull, move: Move) => {
    if (isMoving) {
      // The button keeps the focus meanwhile, which one out of use would lose.
      return;
    }
    setIsMoving(true);
    for (const entry of chosen) {
      const outcome = await moveOne(entry, to, move);
      if (outcome === undefined) {
        // The form says why, and goes on with the rest at the next press.
        setIsMoving(false);
        return;
      }
      setOutcomes((before) => new Map(before).set(entry.id, outcome));
    }
    setMoved({ to, room: move.room });
    focusHeading();
  };

  return (
    <Page
      title={words.title}
      heading={words.headingOfSeveral(room)}
      parent={parent}
    >
      {here.length === 0 ? <p>{words.nobodyToMove}</p> : null}
      {toAdmit === 0 ? null : <p>{words.toAdmitFirst(toAdmit)}</p>}
      {here.length === 0 ? null : (
        <>
          <p>{words.purposeOfSeveral}</p>
          <ChosenCandidates
            label={words.who}
            summary={words.chosenOf(chosen.length, here.length)}
            options={here.map((entry) => {
              const left = entry.attempt?.seconds_left;
              const unheardSince = cutOffSince(entry);
              const standing = isOnBreak(entry)
                ? invigilation.onBreak
                : entry.attempt?.state === "suspended"
                  ? sentenceCase(pausedWords(entry), language)
                  : unheardSince === undefined
                    ? invigilation.writes
                    : sentenceCase(
                        invigilation.isCutOff(
                          shownClock(unheardSince, language),
                        ),
                        language,
                      );
              return {
                value: entry.id,
                label: nameOf(entry),
                description: `${standing}. ${
                  left === undefined
                    ? invigilation.noLimit
                    : invigilation.hasLeft(shownRemaining(left))
                }`,
              };
            })}
            chosen={ids}
            onChoose={setTicked}
          />
          {chosen.length === here.length ? null : (
            <div className="staff-actions">
              <Button
                variant="text"
                onPress={() => {
                  setTicked(here.map((entry) => entry.id));
                }}
              >
                {words.chooseAll(here.length)}
              </Button>
            </div>
          )}
          <Unsaved entries={chosen} />
          <MoveForm
            id={id}
            me={me}
            records={chosen.map((entry) => entry.candidate_record)}
            moving={moving}
            isDisabled={chosen.length === 0}
            submit={(to) =>
              words.moveCount(
                chosen.length,
                to && `${to.title}, ${shownDay(to.opens_at, language)}`,
              )
            }
            onMove={moveChosen}
          />
          <p role="status">
            {isMoving || outcomes.size > 0
              ? words.movedOf(
                  all.filter((outcome) => "added" in outcome).length,
                  all.length + chosen.length,
                )
              : null}
          </p>
          {isMoving ? null : notMoved}
        </>
      )}
    </Page>
  );
}
