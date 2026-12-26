/** The assignments of a staff member to examinations and their rooms. */
import type {
  Assignment,
  ExaminationInFull,
  ListedExamination,
  StaffMember,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useEvery } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../../api/refusal.tsx";
import {
  type Act,
  Button,
  Row,
  Rows,
  Select,
} from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { onceSent } from "../../../forms/once-sent.ts";
import { headingAfter } from "../../../heading.ts";
import { examinationChoice } from "../../../lists/examination-choice.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/part-strings.ts";
import { shownTime } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import {
  type ChosenRoom,
  NO_ROOM,
  RoomField,
  roomIn,
} from "../../examinations/rooms/room-field.tsx";

/**
 * The row of `assignment`, named by the title of its examination, one of those
 * `known` or, where it is closed, read alone.
 */
function AssignmentRow({
  assignment,
  known,
  onUnassign,
}: {
  readonly assignment: Assignment;
  /** The examinations read already, each by its identifier. */
  readonly known: ReadonlyMap<string, ListedExamination>;
  readonly onUnassign: Act;
}): ReactNode {
  const words = settingsStrings.useStrings().staffMembers;
  const { examination: id, room } = assignment;
  const language = useLanguage();
  const listed = known.get(id);
  const { value } = useLoaded<ExaminationInFull>(
    listed === undefined ? `/v1/examinations/${id}` : undefined,
    { isAside: true },
  );
  const examination = listed ?? value;
  const opens = examination && shownTime(examination.opens_at, language);
  const named = words.assignment(
    examination?.title ?? id,
    room ?? words.everyRoom,
  );
  return (
    <Row
      title={named}
      actions={
        <Button
          variant="text"
          label={words.unassignOf(
            opens === undefined ? named : `${named}, ${opens}`,
          )}
          onPress={onUnassign}
        >
          {words.unassign}
        </Button>
      }
    >
      {opens}
    </Row>
  );
}

/**
 * The room of an assignment to `examination`. Its field comes once the rooms
 * are read, or refused, so that none goes while it is typed in.
 */
function AssignedRoom({
  examination,
  ...field
}: {
  readonly examination: string;
  readonly chosen: ChosenRoom;
  readonly onChange: (chosen: ChosenRoom) => void;
  readonly errorMessage?: string;
}): ReactNode {
  const words = settingsStrings.useStrings().staffMembers;
  const { value, refusal } = useLoaded<ExaminationInFull>(
    examination === "" ? undefined : `/v1/examinations/${examination}`,
    { isAside: true },
  );
  return value === undefined && refusal === undefined ? null : (
    <RoomField
      words={{ ...words, noRoom: words.wholeExamination }}
      examination={value}
      {...field}
    />
  );
}

/**
 * The examinations, or rooms of them, the staff member is assigned to, within
 * which they act where an examination has rooms; an administrator adds and
 * removes them, each change replacing the whole list.
 */
export function AssignmentsSection({
  member,
  read,
  onChanged,
}: {
  readonly member: StaffMember;
  /** What a change of the staff member is made on. */
  readonly read: Read;
  readonly onChanged: (member: StaffMember, tag?: string) => void;
}): ReactNode {
  const strings = useStrings();
  const words = settingsStrings.useStrings().staffMembers;
  const say = useToast();
  const saving = useOperation();
  // They may be assigned to those not closed, read by their states, so that
  // the screen does not read every examination the organisation has held.
  const drafts = useEvery<ListedExamination>("/v1/examinations?state=draft");
  const published = useEvery<ListedExamination>(
    "/v1/examinations?state=published",
  );
  const examinations = [...drafts.entries, ...published.entries];
  const [examination, setExamination] = useState("");
  const [assigned, setAssigned] = useState(NO_ROOM);
  // A refusal names the members of the assignment added, which stands last.
  const added = `/assignments/${String(member.assignments.length)}`;
  const rules = {
    [`${added}/examination`]: words.examinationRule,
    [`${added}/room`]: assigned.isOther ? words.otherRoomRule : words.roomRule,
  };
  const language = useLanguage();
  const known = new Map(examinations.map((each) => [each.id, each]));

  const save = async (assignments: readonly Assignment[]) => {
    const saved = await saving.send<StaffMember>(
      "PATCH",
      `/v1/staff-members/${member.id}`,
      {
        body: { assignments },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (saved !== undefined) {
      say(strings.saved);
      onChanged(saved.value, saved.tag);
    }
    return saved !== undefined;
  };
  const unassign = async (assignment: Assignment) => {
    const focusAfter = headingAfter();
    if (await save(member.assignments.filter((kept) => kept !== assignment))) {
      focusAfter({ preventScroll: true });
    }
  };
  const assign = async () => {
    if (examination === "") {
      saving.refuse(`${added}/examination`);
      return;
    }
    const room = roomIn(assigned);
    // Left empty, it would assign every room.
    if (room === undefined) {
      saving.refuse(`${added}/room`);
      return;
    }
    const isAssigned = await save([
      ...member.assignments,
      { examination, room },
    ]);
    if (isAssigned) {
      setAssigned(onceSent(assigned, NO_ROOM));
    }
  };

  return (
    <section className="staff-form">
      <h2>{words.assignmentsHeading}</h2>
      <p>{words.assignmentsPurpose}</p>
      {member.assignments.length === 0 ? (
        <p>{words.noAssignments}</p>
      ) : (
        <Rows
          label={words.assignmentsHeading}
          rows={member.assignments}
          rowKey={(each) => `${each.examination} ${each.room ?? ""}`}
        >
          {(each) => (
            <AssignmentRow
              assignment={each}
              known={known}
              onUnassign={() => unassign(each)}
            />
          )}
        </Rows>
      )}
      <Form operation={saving} rules={rules} onSubmit={assign}>
        <RefusalNotice refusal={drafts.refusal ?? published.refusal} />
        <Select
          label={words.examination}
          options={[
            { value: "", label: words.chooseExamination },
            ...examinations.map((each) => examinationChoice(each, language)),
          ]}
          value={examination}
          onChange={(chosen) => {
            setExamination(chosen);
            setAssigned(NO_ROOM);
          }}
          {...errorAt(saving.refusal, rules, `${added}/examination`)}
        />
        <AssignedRoom
          key={examination}
          examination={examination}
          chosen={assigned}
          onChange={setAssigned}
          {...errorAt(saving.refusal, rules, `${added}/room`)}
        />
        <Button type="submit">{words.assign}</Button>
      </Form>
    </section>
  );
}
