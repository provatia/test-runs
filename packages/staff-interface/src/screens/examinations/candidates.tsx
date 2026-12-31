/**
 * Who takes an examination: the candidates entered, each with where they
 * stand, their room, the parts they chose, and the scores from elsewhere that
 * the test needs of them; and, until it is closed, entering more, from a list,
 * a group at a time, or one by one, in a room where one is given. What is
 * changed of one candidate stands on a screen of its own.
 */
import type {
  AddedEntries,
  Entry,
  ExaminationInFull,
  ListedCandidateRecord,
} from "@provatia/platform-client";
import {
  Fragment,
  type ReactNode,
  useCallback,
  useMemo,
  useState,
} from "react";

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
  Highlight,
  Popover,
  Row,
} from "../../components/index.ts";
import { ListSteps } from "../../forms/list-entry.tsx";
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
  type ExaminationsStrings,
  examinationsStrings,
  listEntryStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { Link } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { type CandidateList, CandidatesImport } from "./candidates-import.tsx";
import { GROUP, isGroupOfOtherRooms, ROOM, standingOf } from "./entering.ts";
import { useFiltered } from "./filtered.ts";
import { calledOf, chosenParts, EachNeeds, useScores } from "./needs.tsx";
import { isUnassigned, ownRoom, type Reach } from "./reach.ts";
import { RoomField, roomIn } from "./rooms/room-field.tsx";
import { isDivisible } from "./rooms/rooms.ts";
import { WithoutRoom } from "./rooms/without-room.tsx";
import { GroupChoice } from "./sentence.tsx";

/** What an entry is found by: its candidate, and its room. */
function textOf(entry: Entry): string {
  return `${entry.name ?? ""} ${entry.reference ?? entry.candidate_record} ${entry.room ?? ""}`;
}

/** What candidates of an examination still lack, and who of them does. */
interface Lack {
  readonly key: string;
  /** Says of how many it is so. */
  readonly say: (count: number) => string;
  readonly entries: readonly Entry[];
}

/**
 * What those of `entries`, not withdrawn, still lack of what the test of
 * `examination` needs: a score, or a part to start, where the test has none
 * but those that candidates choose.
 */
function lacksOf(
  examination: ExaminationInFull,
  entries: readonly Entry[],
  words: ExaminationsStrings["examinations"],
): readonly Lack[] {
  const { candidate_needs: needs } = examination;
  const lack = (
    key: string,
    say: Lack["say"],
    isLackedBy: (entry: Entry) => boolean,
  ): Lack => ({
    key,
    say,
    entries: entries.filter(
      (entry) => entry.state !== "withdrawn" && isLackedBy(entry),
    ),
  });
  return [
    ...(needs?.scores ?? []).map((score) =>
      lack(
        `score ${score.identifier}`,
        (count) => words.without(count, calledOf(score)),
        ({ outcomes = {} }) => !(score.identifier in outcomes),
      ),
    ),
    ...(needs?.every_part_chosen
      ? [
          lack(
            "part",
            words.withoutPart,
            (entry) => chosenParts(needs, entry, examination).length === 0,
          ),
        ]
      : []),
  ].filter((each) => each.entries.length > 0);
}

/** The candidates of the organisation that are not entered, to be added. */
function NotEntered({
  sought,
  entered,
  isAlone,
  room,
  onAdd,
}: {
  /** The start of a name or a reference. */
  readonly sought: string;
  /** The candidate records entered. */
  readonly entered: ReadonlySet<string>;
  /** Whether nobody who is entered has it. */
  readonly isAlone: boolean;
  /** The field of the room they are given. */
  readonly room: ReactNode;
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
    <SteadySection>
      <h2>{label}</h2>
      {room}
      <CandidatesToAdd
        label={label}
        pages={{ ...found, rows }}
        emptyText=""
        onAdd={onAdd}
      />
    </SteadySection>
  );
}

/**
 * The candidates entered in `examination`, and one field that finds both
 * them and, while entries may be added, those to add.
 */
function Entered({
  examination,
  me,
  listed,
  list,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly me: Reach;
  /** The entries, read whole. */
  readonly listed: Every<Entry>;
  /** The list of them as a file. */
  readonly list: CandidateList;
  readonly onChanged: () => void;
}): ReactNode {
  const { examinations: words, invigilation } =
    examinationsStrings.useStrings();
  const { own } = listEntryStrings.useStrings();
  const say = useToast();
  const { written } = useScores();
  const { scopes } = me;
  const { candidate_needs: needs } = examination;
  const { entries, refusal: unread, reload } = listed;
  const seesNobody = isUnassigned(me, examination);
  const isOpen =
    examination.state !== "closed" &&
    scopes.includes("entries:write") &&
    !seesNobody;
  // What stands above the first candidate added here stays, so that the next
  // one to add does not move from under the pointer.
  const [isAdding, setIsAdding] = useState(false);
  const beganEmpty = entries.length === 0 || isAdding;
  const mayEnter =
    (isOpen && scopes.includes("candidates:write")) ||
    (needs !== undefined &&
      needs.scores.length > 0 &&
      scopes.includes("results:write"));
  const [lacking, setLacking] = useState<string>();
  const lacked = useMemo(
    () => lacksOf(examination, entries, words),
    [examination, entries, words],
  );
  const lackedAlone = lacked.find(({ key }) => key === lacking);
  const { found, sought, onSearch } = useFiltered(
    lackedAlone?.entries ?? entries,
    textOf,
  );
  const pages = usePagedRows(`${lackedAlone?.key ?? ""} ${sought}`, found, {
    refusal: unread,
    reload,
  });
  const adding = useOperation({ isOfRows: true });
  const [room, setRoom] = useState(() => ({
    room: ownRoom(me, examination),
    isOther: false,
  }));
  const roomRule = room.isOther ? words.otherRoomRule : words.roomRule;
  const enteredRecords = useMemo(
    () => new Set(entries.map((entry) => entry.candidate_record)),
    [entries],
  );
  const add = async (body: object) => {
    const given = roomIn(room);
    if (given === undefined) {
      adding.refuse(ROOM);
      return;
    }
    const focusAfter = headingAfter();
    const added = await adding.send<AddedEntries>(
      "POST",
      `/v1/examinations/${examination.id}/entries`,
      { body: given === null ? body : { ...body, room: given } },
    );
    if (added !== undefined) {
      const { added: come, withdrawn } = added.value;
      say(
        withdrawn > 0
          ? `${words.entered(come.length)} ${words.list.stayWithdrawn(withdrawn)}`
          : words.entered(come.length),
      );
      // The button pressed goes with the row of the candidate.
      focusAfter({ preventScroll: true });
      setIsAdding(beganEmpty);
      reload();
      onChanged();
    }
  };
  const row = useCallback(
    (entry: Entry) => {
      const reference = entry.reference ?? entry.candidate_record;
      const isOut = entry.state === "withdrawn";
      const chosen =
        needs === undefined ? [] : chosenParts(needs, entry, examination);
      return (
        <Row
          title={
            <Link to={`/examinations/${examination.id}/candidates/${entry.id}`}>
              {entry.name ?? reference}
            </Link>
          }
          value={
            needs === undefined || needs.scores.length === 0
              ? undefined
              : needs.scores.map((needed) => {
                  const { [needed.identifier]: held } = entry.outcomes ?? {};
                  return (
                    <div key={needed.identifier}>
                      <span
                        className={
                          needs.scores.length === 1
                            ? "provatia-visually-hidden"
                            : undefined
                        }
                      >
                        <span lang="">{calledOf(needed)}</span>:{" "}
                      </span>
                      {held === undefined ? (
                        isOut ? (
                          words.noScoreYet
                        ) : (
                          <Highlight>{words.noScoreYet}</Highlight>
                        )
                      ) : held === null ? (
                        words.goesWithout
                      ) : (
                        written(held)
                      )}
                    </div>
                  );
                })
          }
        >
          {reference}
          {entry.room === null ? null : `, ${entry.room}`}
          {chosen.map((part) => (
            <Fragment key={part.identifier}>
              , <span lang="">{calledOf(part)}</span>
            </Fragment>
          ))}
          {examination.state === "draft"
            ? null
            : `, ${standingOf(entry.state, examination.state, words)}`}
        </Row>
      );
    },
    [words, examination, needs, written],
  );
  const isSought = sought !== "";
  const { groupOfOtherRooms } = words;
  const roomField = (
    <RoomField
      words={words}
      examination={examination}
      chosen={room}
      onChange={setRoom}
      {...errorAt(adding.refusal, { [ROOM]: roomRule }, ROOM)}
    />
  );
  return (
    <Page
      title={words.entries}
      parent={{
        to: `/examinations/${examination.id}`,
        title: examination.title,
      }}
      lead={
        beganEmpty && !isOpen ? (
          <p>{seesNobody ? invigilation.askForRoom : words.nobodyEntered}</p>
        ) : (
          <EachNeeds needs={needs} />
        )
      }
      actions={
        beganEmpty ? undefined : (
          <>
            <Button onPress={() => list.save(found)}>
              {words.list.download}
            </Button>
            {mayEnter ? list.choose("secondary") : null}
          </>
        )
      }
    >
      {list.said}
      <RefusalNotice
        refusal={adding.refusal}
        rules={{
          [ROOM]: roomRule,
          ...(isGroupOfOtherRooms(adding.refusal)
            ? { [GROUP]: groupOfOtherRooms, not_assigned: groupOfOtherRooms }
            : {}),
        }}
        isOfRows
      />
      {beganEmpty && isOpen && mayEnter ? (
        <>
          <section className="staff-section">
            <h2>{words.list.many}</h2>
            <ListSteps
              columns={list.columns}
              fileName={`${words.list.fileName} ${examination.title}`}
              note={`${own} ${words.list.note}`}
              choose={list.choose("primary")}
            />
          </section>
          <h2>{words.list.registered}</h2>
        </>
      ) : null}
      {isOpen ? (
        <div className="staff-find">
          <SearchField
            label={beganEmpty ? words.findPerson : words.findOrAdd}
            sought={sought}
            onSearch={onSearch}
          />
          <Popover label={words.addGroup} isFinal>
            {roomField}
            <GroupChoice
              staysOpen={roomIn(room) === undefined}
              onChoose={({ id: group }) => add({ group })}
            />
          </Popover>
        </div>
      ) : entries.length < 10 && !isSought ? null : (
        <SearchField
          label={words.findPerson}
          sought={sought}
          onSearch={onSearch}
        />
      )}
      {entries.length === 0 ||
      (isOpen && isSought && found.length === 0) ? null : (
        <SteadySection>
          <h2>
            {words.enteredCount(
              found.filter(({ state }) => state !== "withdrawn").length,
            )}
          </h2>
          {isOpen && isDivisible(examination) ? (
            <WithoutRoom examination={examination} variant="text" />
          ) : null}
          {lacked.map((each) => (
            <p key={each.key}>
              <Highlight>{each.say(each.entries.length)}</Highlight>{" "}
              <Button
                variant="text"
                onPress={() =>
                  setLacking(each === lackedAlone ? undefined : each.key)
                }
              >
                {each === lackedAlone ? words.showEveryone : words.showThemOnly}
              </Button>
            </p>
          ))}
          {needs?.scores.length === 1 ? (
            <p className="staff-value-head" lang="" aria-hidden>
              {needs.scores.map(calledOf)}
            </p>
          ) : null}
          <Listing
            label={words.entries}
            pages={pages}
            rowKey={({ id }) => id}
            emptyText={words.nobodyFound}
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
          room={roomField}
          onAdd={(records) =>
            add({ candidate_records: records.map(({ id }) => id) })
          }
        />
      ) : null}
    </Page>
  );
}

/** The screen of the candidates of the examination `id`. */
export function ExaminationCandidates({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Reach;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { value, refusal, reload } = useLoaded<ExaminationInFull>(
    `/v1/examinations/${id}`,
  );
  const listed = useEvery<Entry>(`/v1/examinations/${id}/entries`);
  // Counted, sought, and saved before its last page is read, the list would
  // lack candidates and not say so.
  return value === undefined || !listed.isRead ? (
    <UnreadPage
      title={words.entries}
      parent={{ to: `/examinations/${id}`, title: strings.areas.examinations }}
      refusal={refusal ?? listed.refusal}
    />
  ) : (
    <CandidatesImport
      examination={value}
      entries={listed.entries}
      me={me}
      onTaken={() => {
        listed.reload();
        reload();
      }}
    >
      {(list) => (
        <Entered
          examination={value}
          me={me}
          listed={listed}
          list={list}
          onChanged={reload}
        />
      )}
    </CandidatesImport>
  );
}
