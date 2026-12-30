/**
 * One room of an examination: its name, its hours, which are the examination's
 * until it has its own, and who watches over it.
 */
import "./rooms.css";
import type {
  Examination,
  ExaminationInFull,
  ExaminationRoom,
  StaffMember,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { staffMemberName } from "../../../api/actor-names.tsx";
import { useEvery } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  CheckboxGroup,
  DateTimeField,
  TextField,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { Form } from "../../../forms/form.tsx";
import { byName } from "../../../language/by-name.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../../navigation/routing.tsx";
import { shownAt, shownMinutes, shownWindow } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import { OutagesNotice } from "../outages.tsx";
import type { Reach } from "../reach.ts";
import { PrintedBefore, printedQuery, usePrinted } from "./printed-before.tsx";
import {
  assignedToWhole,
  divisionOf,
  given,
  hoursOf,
  isAssigned,
  isDivisible,
  shownHours,
  watches,
} from "./rooms.ts";

/** A room as it is entered. */
interface EnteredRoom {
  readonly name: string;
  /** As a date and time field gives them, both empty for the examination's. */
  readonly opens: string;
  readonly closes: string;
  /** The staff members assigned to it. */
  readonly staff: readonly string[];
}

/** Whether `entered` is an instant, and not empty or the parts of a time begun. */
function isInstant(entered: string): boolean {
  return /^\d{4}-\d{2}-\d{2}T/.test(entered);
}

/** The assignments of `member` with one to `room` of `examination`, or without. */
function assignedTo(
  member: StaffMember,
  examination: string,
  room: string,
  isChosen: boolean,
): StaffMember["assignments"] {
  const others = member.assignments.filter(
    (each) => each.examination !== examination || each.room !== room,
  );
  return isChosen ? [...others, { examination, room }] : others;
}

/**
 * The form of `room`, one of those of `examination`, with those of `members`
 * who may watch over it.
 */
function RoomForm({
  examination,
  read,
  room,
  members,
  onSaved,
}: {
  readonly examination: ExaminationInFull;
  /** What a change of the examination is made on. */
  readonly read: Read;
  readonly room: ExaminationRoom;
  readonly members: readonly StaffMember[];
  /**
   * Is called once all of it is stored, with the name it has then, and with
   * what a slip said of it before and says no more.
   */
  readonly onSaved: (name: string, printed: readonly string[]) => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const names = new Intl.ListFormat(language);
  const saving = useOperation();
  const { id, rooms, maximum_seconds: seconds } = examination;
  const { opens_at: opensAt = "", closes_at: closesAt = "" } = room;
  const [entered, setEntered, discard] = useDraft<EnteredRoom>(
    `room ${id} ${room.name}`,
    {
      name: room.name,
      opens: opensAt,
      closes: closesAt,
      staff: members
        .filter((member) => isAssigned(member, id, room.name))
        .map((member) => member.id),
    },
  );
  const { opens, closes, staff } = entered;
  const name = entered.name.trim();
  // The change gives the rooms in the order they are read, which a refusal
  // names one by.
  const at = `/rooms/${String(rooms.indexOf(room))}`;
  const times = words.hoursRule(
    shownWindow(examination.opens_at, examination.closes_at, language),
  );
  const rules = {
    [`${at}/name`]: words.nameRule,
    [`${at}/opens_at`]: times,
    [`${at}/closes_at`]: times,
  };
  const change = (changed: Partial<EnteredRoom>) => {
    setEntered((before) => ({ ...before, ...changed }));
  };
  const watching = members.filter(watches);
  const everywhere = assignedToWhole(members, id);
  const latest = isInstant(closes) ? closes : examination.closes_at;

  const save = async () => {
    const isRenamed = name !== room.name;
    const isTaken = isRenamed && rooms.some((each) => each.name === name);
    const hasHours = opens !== "" || closes !== "";
    const faults = [
      ...(name === "" || isTaken ? [`${at}/name`] : []),
      ...(hasHours && opens === "" ? [`${at}/opens_at`] : []),
      ...(hasHours && closes === "" ? [`${at}/closes_at`] : []),
    ];
    if (faults.length > 0) {
      saving.refuse(...faults);
      return;
    }
    // Assigned by the name it has, which they follow as it is given another.
    for (const { id: member } of watching.filter(
      (each) => isAssigned(each, id, room.name) !== staff.includes(each.id),
    )) {
      const path = `/v1/staff-members/${member}`;
      const found = await saving.send<StaffMember>("GET", path);
      const isSaved =
        found !== undefined &&
        (await saving.send<StaffMember>("PATCH", path, {
          body: {
            assignments: assignedTo(
              found.value,
              id,
              room.name,
              staff.includes(member),
            ),
          },
          mediaType: "application/merge-patch+json",
          changes: { tag: found.tag, renew: () => Promise.resolve() },
        })) !== undefined;
      if (!isSaved) {
        return;
      }
    }
    const isMoved = opens !== opensAt || closes !== closesAt;
    if (isRenamed || isMoved) {
      const saved = await saving.send<Examination>(
        "PATCH",
        `/v1/examinations/${id}`,
        {
          body: {
            rooms: rooms.map((each) =>
              each === room
                ? {
                    name,
                    opens_at: hasHours ? opens : null,
                    closes_at: hasHours ? closes : null,
                    ...(isRenamed ? { renamed_from: room.name } : {}),
                  }
                : given(each),
            ),
          },
          mediaType: "application/merge-patch+json",
          changes: read,
        },
      );
      if (saved === undefined) {
        return;
      }
    }
    discard();
    onSaved(name, [
      ...(isRenamed ? [room.name] : []),
      ...(isMoved
        ? [shownHours(hoursOf(examination, room.name), examination, language)]
        : []),
    ]);
  };

  return (
    <Form operation={saving} rules={rules} onSubmit={save}>
      <TextField
        label={words.name}
        autoComplete="off"
        isRequired
        value={entered.name}
        onChange={(typed) => change({ name: typed })}
        {...errorAt(saving.refusal, rules, `${at}/name`)}
      />
      <div className="provatia-field">
        <div className="staff-room-hours">
          <DateTimeField
            label={words.opens}
            partLabels={strings.time.parts}
            value={opens}
            onChange={(instant) => change({ opens: instant })}
            {...errorAt(saving.refusal, rules, `${at}/opens_at`)}
          />
          <DateTimeField
            label={words.closes}
            partLabels={strings.time.parts}
            value={closes}
            onChange={(instant) => change({ closes: instant })}
            {...errorAt(saving.refusal, rules, `${at}/closes_at`)}
          />
        </div>
        <p className="provatia-field-description">
          {seconds === undefined
            ? null
            : `${words.finishes(
                shownMinutes(Math.ceil(seconds / 60), language),
                shownAt(
                  new Date(Date.parse(latest) + seconds * 1000).toISOString(),
                  language,
                ),
              )} `}
          {words.asExamination}
        </p>
      </div>
      {watching.length === 0 ? null : (
        <CheckboxGroup
          label={words.staff}
          {...(everywhere.length === 0
            ? {}
            : {
                description: words.watchEverywhere(
                  names.format(
                    everywhere.map((each) => staffMemberName(each, strings)),
                  ),
                ),
              })}
          options={watching
            .filter((each) => !everywhere.includes(each))
            .map((each) => ({
              value: each.id,
              label: staffMemberName(each, strings),
            }))}
          value={staff}
          onChange={(chosen) => change({ staff: chosen })}
        />
      )}
      <Button variant="primary" type="submit">
        {strings.save}
      </Button>
    </Form>
  );
}

/**
 * The room `name` of the examination `id`, for `me`, who may change the
 * examination; an administrator assigns its staff too.
 */
export function RoomScreen({
  id,
  name,
  me,
}: {
  readonly id: string;
  readonly name: string;
  readonly me: Reach;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const names = new Intl.ListFormat(language);
  const say = useToast();
  const navigate = useNavigate();
  const printedBefore = usePrinted();
  const path = `/examinations/${id}`;
  const {
    value: examination,
    tag,
    refusal,
    reload,
    renew,
  } = useLoaded<ExaminationInFull>(`/v1${path}`);
  const assignsStaff = me.roles.includes("administrator");
  const members = useEvery<StaffMember>(
    assignsStaff ? "/v1/staff-members" : undefined,
  );
  const parent = { to: `${path}/rooms`, title: words.title };
  if (examination === undefined || (assignsStaff && !members.isRead)) {
    return (
      <UnreadPage
        title={name}
        parent={parent}
        refusal={refusal ?? members.refusal}
      />
    );
  }
  const room = examination.rooms.find((each) => each.name === name);
  if (room === undefined) {
    return (
      <Page title={name} parent={parent}>
        <p>{words.isGone}</p>
      </Page>
    );
  }
  return (
    <Page
      title={name}
      parent={parent}
      lead={
        <p>
          <Link to={`${path}/candidates`}>
            {words.candidates(room.entries)}
          </Link>
        </p>
      }
    >
      <PrintedBefore
        to={`${path}/access-codes?${new URLSearchParams({ room: name }).toString()}`}
        count={room.entries}
      />
      <OutagesNotice examination={examination} />
      <RoomForm
        examination={examination}
        read={{ tag, renew }}
        room={room}
        members={byName(
          members.entries,
          (member) => staffMemberName(member, strings),
          language,
        )}
        onSaved={(saved, printed) => {
          say(strings.saved);
          const isPrinted =
            examination.state === "published" &&
            room.entries > 0 &&
            printed.length > 0;
          // Slips printed before two changes say what was before the first.
          navigate(
            `${path}/rooms/${encodeURIComponent(saved)}${
              isPrinted
                ? printedQuery(printedBefore ?? names.format(printed))
                : window.location.search
            }`,
          );
          reload();
          members.reload();
        }}
      />
      {isDivisible(examination, name) ? (
        <section className="staff-step">
          <h2>{words.unused}</h2>
          <ActionLink to={path + divisionOf(name)}>
            {words.divideElsewhere(room.without_attempt)}
          </ActionLink>
        </section>
      ) : null}
    </Page>
  );
}
