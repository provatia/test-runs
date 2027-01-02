/**
 * The candidates who did not take a closed examination, whether they never
 * came or were not admitted, entered in another, as in a make-up examination,
 * which gives them new access codes. The entries of the first are left as
 * they are.
 */
import type {
  AddedEntries,
  Entry,
  ExaminationInFull,
  ListedExamination,
  Me,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useEvery } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { OfRows, RefusalNotice } from "../../api/refusal.tsx";
import { Button, Notice, Row, Rows } from "../../components/index.ts";
import { focusHeading } from "../../heading.ts";
import { sentenceCase } from "../../language/sentence-case.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { ActionLink } from "../../navigation/routing.tsx";
import { shownMoment } from "../../time/shown.ts";
import { useToast } from "../../toast.tsx";
import { ChosenCandidates } from "./chosen-candidates.tsx";
import { Appointment } from "./invigilation/move.tsx";
import { nameOf } from "./invigilation/observation.ts";
import { isOf, LeftOutNotice, useLeftOut } from "./left-out.tsx";
import { partsOf } from "./named.ts";
import { NewCodes } from "./new-codes.tsx";
import { describedBy, useOthers } from "./others.ts";
import { roomsWithin } from "./reach.ts";
import { haveHours, roomsOf, shownHours } from "./rooms/rooms.ts";

/** What entering the absent has come to. */
interface Entered {
  readonly examination: ExaminationInFull;
  readonly room: string | undefined;
  readonly added: readonly Entry[];
  /** How many had an entry in the examination before. */
  readonly alreadyThere: number;
}

/** The most who are named as entered before. */
const NAMED = 10;

/** Who of the absent of the examination `from` is in `examination` already. */
function EnteredBefore({
  examination,
  from,
}: {
  readonly examination: string;
  readonly from: string;
}): ReactNode {
  const words = examinationsStrings.useStrings().absences;
  const list = new Intl.ListFormat(useLanguage());
  const { entries } = useEvery<Entry>(
    `/v1/examinations/${examination}/entries?absent_from=${from}`,
    { isAside: true },
  );
  const entered = entries.filter(({ state }) => state !== "withdrawn");
  const names = entered.slice(0, NAMED).map(nameOf);
  const more = entered.length - names.length;
  return names.length === 0 ? null : (
    <p>
      {words.alreadyIn(
        list.format(more === 0 ? names : [...names, words.others(more)]),
      )}
    </p>
  );
}

/** The screen of the absent of the examination `id`, for `me`. */
export function AbsentCandidates({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Me;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const { absences: words, examinations, moves } = areaStrings;
  const language = useLanguage();
  const say = useToast();
  const path = `/v1/examinations/${id}`;
  const first = useLoaded<ExaminationInFull>(path);
  const neverCame = useEvery<Entry>(`${path}/entries?state=absent`);
  const notAdmitted = useEvery<Entry>(`${path}/entries?state=refused`);
  const absent = [...neverCame.entries, ...notAdmitted.entries];
  const { others, isRead, refusal } = useOthers(id, first.value?.test);
  const entering = useOperation({ isOfRows: true });
  const { told, mayGo } = useLeftOut(id, entering);
  /** The candidate records chosen, all of the absent until one is left out. */
  const [ticked, setTicked] = useState<readonly string[]>();
  /** The examination chosen, whose room is to be chosen too. */
  const [withRooms, setWithRooms] = useState<ExaminationInFull>();
  const [entered, setEntered] = useState<Entered>();
  const parent = {
    to: `/examinations/${id}`,
    title: first.value?.title ?? strings.areas.examinations,
  };
  const unread = neverCame.refusal ?? notAdmitted.refusal;
  if (
    first.value === undefined ||
    !neverCame.isRead ||
    !notAdmitted.isRead ||
    unread !== undefined
  ) {
    return (
      <UnreadPage
        title={words.title}
        parent={parent}
        refusal={first.refusal ?? unread}
      />
    );
  }
  if (entered !== undefined) {
    const { examination, room, added, alreadyThere } = entered;
    const [one] = added;
    const named = absent.find(
      (entry) => entry.candidate_record === one?.candidate_record,
    );
    return (
      <Page
        title={words.entered(
          added.length,
          named === undefined ? "" : nameOf(named),
          examination.title,
        )}
        parent={parent}
        lead={
          <Appointment examination={examination} room={room}>
            {". "}
            {words.stays(first.value.title)}
          </Appointment>
        }
      >
        <NewCodes
          examination={examination}
          added={added}
          known={absent}
          alreadyThere={alreadyThere}
          me={me}
        />
      </Page>
    );
  }

  const chosen = ticked ?? absent.map((entry) => entry.candidate_record);
  /** Enters those chosen in the examination `to`, once its room is known. */
  const enter = async (to: string, inRoom?: string) => {
    const read = await entering.send<ExaminationInFull>(
      "GET",
      `/v1/examinations/${to}`,
    );
    if (read === undefined) {
      return;
    }
    const examination = read.value;
    const [only, ...more] = roomsOf(examination, [], language);
    if (inRoom === undefined && more.length > 0) {
      setWithRooms(examination);
      focusHeading();
      return;
    }
    const room = inRoom ?? only?.name;
    const { title } = examination;
    if (!(await mayGo({ to, title, room, records: chosen }))) {
      return;
    }
    const added: Entry[] = [];
    for (const part of partsOf(chosen)) {
      const answer = await entering.send<AddedEntries>(
        "POST",
        `/v1/examinations/${to}/entries`,
        { body: { candidate_records: part, room, take_along_from: id } },
      );
      if (answer === undefined) {
        if (added.length > 0) {
          say(examinations.entered(added.length));
        }
        return;
      }
      added.push(...answer.value.added);
    }
    setEntered({
      examination,
      room,
      added,
      alreadyThere: chosen.length - added.length,
    });
    focusHeading();
  };
  // Told of others, once somebody else is chosen.
  const notice =
    told !== undefined && isOf(told, { to: told.to, records: chosen }) ? (
      <OfRows>
        <LeftOutNotice told={told} from={first.value} />
      </OfRows>
    ) : null;
  /** The button that enters those chosen in what is called `name`. */
  const button = (
    name: string,
    isFirst: boolean,
    press: () => Promise<void>,
  ) => (
    <Button
      variant={isFirst ? "primary" : "secondary"}
      label={examinations.ofExamination(words.enterCount(chosen.length), name)}
      isDisabled={chosen.length === 0}
      onPress={press}
    >
      {words.enterCount(chosen.length)}
    </Button>
  );

  if (withRooms !== undefined) {
    const all = roomsOf(withRooms, [], language);
    const within = roomsWithin(me, withRooms, all);
    // All of them stay, since an administrator may assign them meanwhile.
    const rooms = within ?? all;
    return (
      <Page
        title={words.title}
        heading={words.whichRoom(withRooms.title)}
        parent={parent}
      >
        <RefusalNotice refusal={entering.refusal} isOfRows />
        {within === undefined ? (
          <Notice tone="error">{moves.toBeAssigned(withRooms.title)}</Notice>
        ) : null}
        {notice}
        <Rows label={words.rooms} rows={rooms} rowKey={({ name }) => name}>
          {(room) => (
            <Row
              title={room.name}
              actions={button(room.name, room === rooms[0], () =>
                enter(withRooms.id, room.name),
              )}
            >
              {haveHours(withRooms)
                ? sentenceCase(shownHours(room, withRooms, language), language)
                : null}
            </Row>
          )}
        </Rows>
        <div className="staff-actions">
          <Button
            variant="text"
            onPress={() => {
              setWithRooms(undefined);
              focusHeading();
            }}
          >
            {words.anotherExamination}
          </Button>
        </div>
      </Page>
    );
  }
  if (first.value.state !== "closed" || absent.length === 0) {
    return (
      <Page title={words.title} parent={parent}>
        <p>{first.value.state === "closed" ? words.nobody : words.notClosed}</p>
      </Page>
    );
  }
  const hasNone = isRead && others.length === 0;
  return (
    <Page title={words.title} parent={parent}>
      <ChosenCandidates
        label={words.who}
        summary={words.chosenOf(chosen.length, absent.length)}
        options={absent.map((entry) => ({
          value: entry.candidate_record,
          label: nameOf(entry),
          description: [
            entry.reference ?? [],
            entry.state === "refused" ? words.notAdmitted : [],
          ]
            .flat()
            .join(". "),
        }))}
        chosen={chosen}
        onChoose={setTicked}
      />
      <section className="staff-section">
        <h2>{words.whichExamination}</h2>
        <RefusalNotice refusal={refusal ?? entering.refusal} isOfRows />
        {notice}
        {hasNone ? (
          <p>{words.noOther}</p>
        ) : (
          <Rows<ListedExamination>
            label={strings.areas.examinations}
            rows={others}
            rowKey={(each) => each.id}
          >
            {(each) => (
              <Row
                title={each.title}
                actions={button(each.title, each === others[0], () =>
                  enter(each.id),
                )}
              >
                {describedBy(
                  sentenceCase(shownMoment(each.opens_at, language), language),
                  each,
                  areaStrings,
                )}
                {each.test === first.value?.test ? (
                  <EnteredBefore examination={each.id} from={id} />
                ) : null}
              </Row>
            )}
          </Rows>
        )}
        <div className="staff-actions">
          <ActionLink
            to={`/examinations/new?absent=${id}`}
            variant={hasNone ? "primary" : "text"}
          >
            {words.create}
          </ActionLink>
        </div>
      </section>
    </Page>
  );
}
