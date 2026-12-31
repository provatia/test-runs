/**
 * Moving entries to another examination, as a candidate taken ill to a
 * make-up examination, with the reason: each entry is withdrawn, and the
 * other examination has an entry of the candidate that has made no attempt,
 * whose new access code is shown next.
 */
import type {
  Entry,
  ExaminationInFull,
  LeftOut,
  ListedExamination,
  Me,
  MovedEntry,
  ObservedEntry,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { type Operation, useOperation } from "../../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  Notice,
  Select,
  TextField,
} from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { focusHeading } from "../../../heading.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { examinationChoice } from "../../../lists/examination-choice.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { shownMoment } from "../../../time/shown.ts";
import {
  isOf,
  LeftBehindNotice,
  LeftOutNotice,
  useLeftOut,
} from "../left-out.tsx";
import { NewCodes } from "../new-codes.tsx";
import { describedBy, useOthers } from "../others.ts";
import { type Reach, roomsWithin } from "../reach.ts";
import { hoursOf, roomChoices } from "../rooms/rooms.ts";
import { StandardisedNote } from "../standardised-note.tsx";
import { nameOf, OBSERVED_AFTER_MILLISECONDS } from "./observation.ts";
import { Unsaved } from "./unsaved.tsx";

/** The lines the reason starts with. */
const REASON_LINES = 3;

/** The pointer of the room in the request. */
const ROOM = "/room";

/** Where entries are moved, and why, as the request of each says. */
export interface Move {
  readonly examination: string;
  readonly reason: string;
  readonly room?: string;
}

/**
 * The form that asks `me` where the entries of the candidate records
 * `records`, of the examination `id`, go on, and why. `submit` names its
 * button once an examination is chosen, and before.
 */
export function MoveForm({
  id,
  me,
  records,
  moving,
  submit,
  isDisabled = false,
  onMove,
}: {
  readonly id: string;
  readonly me: Reach;
  readonly records: readonly string[];
  readonly moving: Operation;
  readonly submit: (to: ListedExamination | undefined) => string;
  readonly isDisabled?: boolean;
  /** Moves them to the examination `to`, as `move` says. */
  readonly onMove: (to: ExaminationInFull, move: Move) => Promise<void>;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.moves;
  const language = useLanguage();
  const first = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const { others, isRead, refusal } = useOthers(id, first.value?.test);
  const [to, setTo] = useState("");
  const target = useLoaded<ExaminationInFull>(
    to === "" ? undefined : `/v1/examinations/${to}`,
  );
  const [chosenRoom, setRoom] = useState("");
  const [reason, setReason] = useState("");
  // One read before stays until that of another examination is read.
  const chosen = target.value?.id === to ? target.value : undefined;
  const all = chosen === undefined ? [] : roomChoices(chosen, language);
  const within = chosen && roomsWithin(me, chosen, all);
  // All of them stay, since an administrator may assign them meanwhile.
  const rooms = within ?? all;
  const only = rooms.length === 1 ? rooms[0]?.name : chosenRoom;
  const room = only === "" ? undefined : only;
  const { told, mayGo } = useLeftOut(id, moving);
  return (
    <>
      <RefusalNotice refusal={refusal ?? target.refusal} />
      <Form
        operation={moving}
        rules={words.rules}
        onSubmit={async () => {
          if (chosen === undefined) {
            moving.refuse("/examination");
          } else if (rooms.length > 0 && room === undefined) {
            moving.refuse(ROOM);
          } else if (await mayGo({ to, title: chosen.title, room, records })) {
            await onMove(chosen, {
              examination: to,
              reason,
              ...(room === undefined ? {} : { room }),
            });
          }
        }}
      >
        <Select
          label={words.to}
          {...(isRead && others.length === 0
            ? { description: words.noneToMoveTo }
            : {})}
          options={[
            { value: "", label: words.choose },
            ...others.map((examination) => {
              const { value, label } = examinationChoice(examination, language);
              return {
                value,
                label: describedBy(label, examination, areaStrings),
              };
            }),
          ]}
          value={to}
          onChange={(other) => {
            setTo(other);
            setRoom("");
          }}
          {...errorAt(moving.refusal, words.rules, "/examination")}
        />
        {chosen !== undefined && within === undefined ? (
          <Notice tone="error">{words.toBeAssigned(chosen.title)}</Notice>
        ) : null}
        <StandardisedNote scores={first.value?.cohort_scores} isLeft />
        {all.length < 2 ? null : (
          <Select
            label={words.room}
            options={[
              ...(rooms.length === 1
                ? []
                : [{ value: "", label: words.chooseRoom }]),
              ...rooms.map(({ name, label }) => ({ value: name, label })),
            ]}
            value={room ?? ""}
            onChange={setRoom}
            {...errorAt(moving.refusal, words.rules, ROOM)}
          />
        )}
        <TextField
          label={words.reason}
          description={words.reasonDescription}
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={setReason}
          {...errorAt(moving.refusal, words.rules, "/reason")}
        />
        {told !== undefined && isOf(told, { to, records }) ? (
          <LeftOutNotice told={told} from={first.value} />
        ) : null}
        <Button
          type="submit"
          variant="primary"
          isDisabled={
            isDisabled ||
            (to !== "" && chosen === undefined && target.refusal === undefined)
          }
        >
          {submit(others.find((each) => each.id === to))}
        </Button>
      </Form>
    </>
  );
}

/** From when those in `room` of `examination`, or in none, may enter, and `children`. */
export function Appointment({
  examination,
  room = null,
  children,
}: {
  readonly examination: ExaminationInFull;
  readonly room: string | null | undefined;
  readonly children?: ReactNode;
}): ReactNode {
  const language = useLanguage();
  return (
    <p>
      {sentenceCase(
        [shownMoment(hoursOf(examination, room).opens_at, language), room]
          .filter((part) => part !== null)
          .join(", "),
        language,
      )}
      {children}
    </p>
  );
}

/** The move of the entry `entry` of the examination `id`, by `me`. */
export function MoveEntryScreen({
  id,
  entry,
  me,
}: {
  readonly id: string;
  readonly entry: string;
  readonly me: Me;
}): ReactNode {
  const { moves: words, invigilation } = examinationsStrings.useStrings();
  const moving = useOperation();
  const path = `/v1/examinations/${id}/entries/${entry}`;
  const held = useLoaded<Entry>(path);
  const observed = useLoaded<ObservedEntry>(
    held.value?.attempt_open === true ? `${path}/observation` : undefined,
    { isAside: true, followedAfter: OBSERVED_AFTER_MILLISECONDS },
  ).value;
  const [moved, setMoved] = useState<{
    readonly to: ExaminationInFull;
    readonly added: Entry;
    readonly leftOut: readonly LeftOut[];
  }>();
  if (held.value === undefined) {
    return (
      <UnreadPage
        title={words.title}
        parent={{
          to: `/examinations/${id}/invigilation/${entry}`,
          title: words.candidate,
        }}
        refusal={held.refusal}
      />
    );
  }
  const name = nameOf(held.value);
  if (moved !== undefined) {
    const { to, added, leftOut } = moved;
    return (
      <Page
        title={words.moved(name, to.title)}
        parent={{
          to: `/examinations/${id}/invigilation`,
          title: invigilation.title,
        }}
        lead={<Appointment examination={to} room={added.room} />}
      >
        <LeftBehindNotice leftOut={leftOut} title={to.title} from={id} />
        <NewCodes examination={to} added={[added]} known={[held.value]} me={me}>
          <p>{words.formerCode}</p>
        </NewCodes>
      </Page>
    );
  }
  const { attempt = null, attempt_open: isOpen } = held.value;
  return (
    <Page
      title={words.title}
      heading={words.heading(name)}
      parent={{ to: `/examinations/${id}/invigilation/${entry}`, title: name }}
    >
      <p>{words.purpose}</p>
      <p>
        {isOpen
          ? words.standing.open
          : attempt === null
            ? words.standing.notBegun
            : words.standing.ended}
      </p>
      {isOpen ? (
        <Unsaved entries={observed === undefined ? [] : [observed]} isAlone />
      ) : (
        <p>{words.takeBack}</p>
      )}
      <MoveForm
        id={id}
        me={me}
        records={[held.value.candidate_record]}
        moving={moving}
        submit={() => words.move(name)}
        onMove={async (to, move) => {
          const answer = await moving.send<MovedEntry>("POST", `${path}/move`, {
            body: { ...move, attempt, attempt_open: isOpen },
            // Refused, the page says where the candidate stands now.
            changes: { tag: undefined, renew: held.renew },
          });
          if (answer !== undefined) {
            const { added, left_out: leftOut } = answer.value;
            setMoved({ to, added, leftOut });
            focusHeading();
          }
        }}
      />
    </Page>
  );
}
