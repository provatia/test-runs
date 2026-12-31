/**
 * The rooms of an examination: how many candidates sit in each, who watches
 * over it, and when its candidates may start. One is added by its name alone,
 * and those of the candidates who have none are led on to their division. A
 * room that nobody is assigned to itself stands out before the day, on which
 * nobody there may be able to let a candidate in: whoever created the
 * examination is assigned to every room, wherever they are.
 */
import "./rooms.css";
import type {
  Examination,
  ExaminationInFull,
  ExaminationRoom,
  StaffMember,
} from "@provatia/platform-client";
import { type ReactNode, useRef, useState } from "react";

import { staffMemberName } from "../../../api/actor-names.tsx";
import { useEvery } from "../../../api/lists.ts";
import { useChanging, useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  Highlight,
  Row,
  Rows,
  TextField,
} from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { onceSent } from "../../../forms/once-sent.ts";
import { headingAfter } from "../../../heading.ts";
import { byName } from "../../../language/by-name.ts";
import { asSeen } from "../../../language/entered-text.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownWindow } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import type { Reach } from "../reach.ts";
import { PrintedBefore } from "./printed-before.tsx";
import { RoomTime } from "./room-time.tsx";
import {
  assignedToWhole,
  given,
  haveHours,
  isDivisible,
  type Room,
  roomsOf,
  shownHours,
} from "./rooms.ts";
import { WithoutRoom } from "./without-room.tsx";

/**
 * The rooms of the examination `id`, for `me`, who may change it; the staff
 * of each are for an administrator, who assigns them.
 */
export function RoomsScreen({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Reach;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const names = new Intl.ListFormat(language);
  const say = useToast();
  const path = `/examinations/${id}`;
  const loaded = useLoaded<ExaminationInFull>(`/v1${path}`);
  const { value: examination, read, onChanged } = useChanging(loaded);
  const changing = useOperation();
  const [name, setName] = useState("");
  const field = useRef<HTMLDivElement>(null);
  const seesStaff = me.roles.includes("administrator");
  const members = useEvery<StaffMember>(
    seesStaff ? "/v1/staff-members" : undefined,
  );
  const parent = {
    to: path,
    title: examination?.title ?? strings.areas.examinations,
  };
  if (examination === undefined || (seesStaff && !members.isRead)) {
    return (
      <UnreadPage
        title={words.title}
        parent={parent}
        refusal={loaded.refusal ?? members.refusal}
      />
    );
  }
  const { rooms: held, without_room: without } = examination;
  const staff = byName(
    members.entries,
    (member) => staffMemberName(member, strings),
    language,
  );
  const rooms = roomsOf(examination, staff, language);
  const areTimed = haveHours(examination);
  const everywhere = assignedToWhole(staff, id);
  const namesOf = (some: readonly StaffMember[]) =>
    names.format(some.map((each) => staffMemberName(each, strings)));
  const isOpen = examination.state !== "closed";
  // A room added stands last in the change, which a refusal names.
  const added = `/rooms/${String(held.length)}/name`;
  const rules = { [added]: words.nameRule };

  /** Gives the examination `next`, in the place of the rooms read as `on`. */
  const change = async (next: readonly ExaminationRoom[], on = read) => {
    const changed = await changing.send<Examination>("PATCH", `/v1${path}`, {
      body: { rooms: next.map(given) },
      mediaType: "application/merge-patch+json",
      changes: on,
    });
    if (changed !== undefined) {
      onChanged({ ...examination, ...changed.value }, changed.tag);
    }
    return changed;
  };
  const add = async () => {
    if (changing.isPending) {
      return;
    }
    const room = asSeen(name);
    if (room === "" || held.some((each) => each.name === room)) {
      changing.refuse(added);
      return;
    }
    // The next is typed while this one is on its way.
    setName("");
    field.current?.querySelector("input")?.focus();
    const isAdded = await change([
      ...held,
      { name: room, entries: 0, without_attempt: 0 },
    ]);
    if (isAdded === undefined) {
      setName(onceSent("", name));
    } else {
      say(words.added(room));
    }
  };
  const remove = async (room: Room) => {
    const focusAfter = headingAfter();
    const removed = await change(
      held.filter((each) => each.name !== room.name),
    );
    if (removed !== undefined) {
      say(words.removed(room.name), () =>
        change(held, { ...read, tag: removed.tag }),
      );
      // The button pressed goes with the row of the room.
      focusAfter({ preventScroll: true });
    }
  };

  return (
    <Page
      title={words.title}
      parent={parent}
      lead={
        <p>
          {sentenceCase(
            shownWindow(examination.opens_at, examination.closes_at, language),
            language,
          )}
          . {words.sameTest}
        </p>
      }
    >
      <PrintedBefore to={`${path}/access-codes`} count={examination.entries} />
      {isOpen ? (
        <div ref={field}>
          <Form operation={changing} rules={rules} onSubmit={add}>
            <TextField
              label={words.name}
              autoComplete="off"
              isRequired
              value={name}
              onChange={setName}
              {...errorAt(changing.refusal, rules, added)}
            />
            <Button
              variant={isDivisible(examination) ? "secondary" : "primary"}
              type="submit"
            >
              {words.add}
            </Button>
          </Form>
        </div>
      ) : null}
      {without.entries === 0 ? null : (
        <WithoutRoom examination={examination} variant="primary" />
      )}
      {rooms.length === 0 ? (
        <p>{words.none}</p>
      ) : (
        <section className="staff-section">
          {everywhere.length === 0 ? null : (
            <p>{words.watchEverywhere(namesOf(everywhere))}</p>
          )}
          <div className="staff-rooms-head">
            <h2>
              {words.count(rooms.length, examination.entries - without.entries)}
            </h2>
            <span>{words.mayStart}</span>
          </div>
          {isOpen && rooms.length > 1 ? (
            <div className="staff-actions">
              <ActionLink to={`${path}/room-times`}>{words.several}</ActionLink>
            </div>
          ) : null}
          <Rows label={words.title} rows={rooms} rowKey={(room) => room.name}>
            {(room) => (
              <Row
                title={
                  <Link to={`${path}/rooms/${encodeURIComponent(room.name)}`}>
                    {room.name}
                  </Link>
                }
                value={sentenceCase(
                  shownHours(room, examination, language),
                  language,
                )}
                actions={
                  isOpen && room.candidates === 0 ? (
                    <Button
                      label={words.removeRoom(room.name)}
                      variant="text"
                      onPress={() => remove(room)}
                    >
                      {words.remove}
                    </Button>
                  ) : undefined
                }
              >
                {words.candidates(room.candidates)}
                {areTimed && !room.isTimed ? `, ${words.untimed}` : null}
                {!seesStaff ? null : room.staff.length > 0 ? (
                  `, ${words.watchedBy(namesOf(room.staff))}`
                ) : room.candidates === 0 ? (
                  `, ${words.unwatched}`
                ) : (
                  <>
                    , <Highlight>{words.unwatched}</Highlight>
                  </>
                )}
                <RoomTime
                  examination={examination}
                  name={room.name}
                  closes={room.closes_at}
                  isListed
                />
              </Row>
            )}
          </Rows>
        </section>
      )}
    </Page>
  );
}
