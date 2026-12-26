/**
 * The rooms of an examination: how many candidates sit in each, who watches
 * over it, and when its candidates may start. A room that nobody is assigned
 * to itself stands out before the day, on which nobody there may be able to
 * let a candidate in: whoever created the examination is assigned to every
 * room, wherever they are.
 */
import "./rooms.css";
import type { ExaminationInFull, StaffMember } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { staffMemberName } from "../../../api/actor-names.tsx";
import { useEvery } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { Highlight, Row, Rows } from "../../../components/index.ts";
import { byName } from "../../../language/by-name.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownWindow } from "../../../time/shown.ts";
import type { Reach } from "../reach.ts";
import { assignedToWhole, roomsOf, shownHours } from "./rooms.ts";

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
  const path = `/examinations/${id}`;
  const { value: examination, refusal } = useLoaded<ExaminationInFull>(
    `/v1${path}`,
  );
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
        refusal={refusal ?? members.refusal}
      />
    );
  }
  const staff = byName(
    members.entries,
    (member) => staffMemberName(member, strings),
    language,
  );
  const rooms = roomsOf(examination, staff, language);
  const everywhere = assignedToWhole(staff, id);
  const namesOf = (some: readonly StaffMember[]) =>
    names.format(some.map((each) => staffMemberName(each, strings)));
  const placed = rooms.reduce((sum, { candidates }) => sum + candidates, 0);
  const without = examination.entries - placed;
  return (
    <Page
      title={words.title}
      parent={parent}
      lead={
        <p>
          {shownWindow(examination.opens_at, examination.closes_at, language)}.{" "}
          {words.sameTest}
        </p>
      }
      actions={<ActionLink to={`${path}/new-room`}>{words.add}</ActionLink>}
    >
      {without > 0 && rooms.length > 0 ? (
        <p>
          <Highlight>{words.withoutRoom(without)}</Highlight>
        </p>
      ) : null}
      {everywhere.length > 0 && rooms.length > 0 ? (
        <p>{words.watchEverywhere(namesOf(everywhere))}</p>
      ) : null}
      {rooms.length === 0 ? (
        <p>{words.none}</p>
      ) : (
        <section className="staff-section">
          <div className="staff-rooms-head">
            <h2>{words.count(rooms.length, placed)}</h2>
            <span>{words.mayStart}</span>
          </div>
          <Rows label={words.title} rows={rooms} rowKey={({ name }) => name}>
            {(room) => (
              <Row
                title={
                  <Link to={`${path}/rooms/${encodeURIComponent(room.name)}`}>
                    {room.name}
                  </Link>
                }
                value={shownHours(room, examination, language)}
              >
                {words.candidates(room.candidates)}
                {!seesStaff ? null : room.staff.length > 0 ? (
                  `, ${words.watchedBy(namesOf(room.staff))}`
                ) : room.candidates === 0 ? (
                  `, ${words.unwatched}`
                ) : (
                  <>
                    , <Highlight>{words.unwatched}</Highlight>
                  </>
                )}
              </Row>
            )}
          </Rows>
        </section>
      )}
    </Page>
  );
}
