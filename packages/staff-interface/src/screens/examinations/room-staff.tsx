/**
 * Who watches over each room of an examination, for an administrator, who
 * assigns them on their own screens: a room without anyone stands out
 * before the day, on which nobody there could let a candidate in.
 */
import type { ExaminationInFull, StaffMember } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { staffMemberName } from "../../api/actor-names.tsx";
import { useEvery } from "../../api/loading.ts";
import { Highlight, Row, Rows } from "../../components/index.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { Link } from "../../navigation/routing.tsx";

/**
 * Whether `member` lets in the candidates of the room `room` of
 * `examination`, by an assignment to it or to the whole examination.
 */
function watchesOver(
  { active, roles, assignments }: StaffMember,
  examination: string,
  room: string,
): boolean {
  return (
    active &&
    (roles.includes("invigilator") || roles.includes("coordinator")) &&
    assignments.some(
      (each) =>
        each.examination === examination && (each.room ?? room) === room,
    )
  );
}

/** The rooms of `examination`, each with its staff, where it has any. */
export function RoomStaff({
  examination: { id, rooms },
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const names = new Intl.ListFormat(useLanguage());
  const { entries: members, isRead } = useEvery<StaffMember>(
    rooms.length === 0 ? undefined : "/v1/staff-members",
    { isAside: true },
  );
  return !isRead || rooms.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.roomStaff}</h2>
      <Rows label={words.roomStaff} rows={rooms} rowKey={(room) => room}>
        {(room) => {
          const watching = members.filter((member) =>
            watchesOver(member, id, room),
          );
          return (
            <Row title={room}>
              {watching.length === 0 ? (
                <>
                  <Highlight>{words.roomWithoutStaff}</Highlight>{" "}
                  <Link to="/settings/staff-members">{words.assignStaff}</Link>
                </>
              ) : (
                names.format(
                  watching.map((member) => staffMemberName(member, strings)),
                )
              )}
            </Row>
          );
        }}
      </Rows>
    </section>
  );
}
