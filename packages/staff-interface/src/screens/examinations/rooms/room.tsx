/**
 * One room of an examination: its hours, which are the examination's until it
 * has its own, and who watches over it.
 */
import "./rooms.css";
import type {
  Examination,
  ExaminationInFull,
  RoomChanged,
  StaffMember,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { staffMemberName } from "../../../api/actor-names.tsx";
import { useEvery } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  CheckboxGroup,
  DateTimeField,
  Notice,
  Select,
  TextField,
} from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { useDraft } from "../../../forms/drafts.tsx";
import { Form } from "../../../forms/form.tsx";
import { byName } from "../../../language/by-name.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import {
  ActionLink,
  Link,
  useNavigate,
  useQuery,
} from "../../../navigation/routing.tsx";
import {
  shownClock,
  shownEnd,
  shownMinutes,
  shownWindow,
} from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import type { Reach } from "../reach.ts";
import {
  assignedToWhole,
  hoursOf,
  isAssigned,
  roomsOf,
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

/** Where a new room is refused of which its name alone is entered. */
const NAME_ALONE = "/room";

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
 * The form of the room `name` of `examination`, or of a new one, with those
 * of `members` who may watch over it; `onHoursChanged` is called once other
 * hours of it are stored, whatever comes of its staff after them, and
 * `onSaved`, with its name, once all of it is.
 */
function RoomForm({
  examination,
  read,
  name,
  members,
  onHoursChanged,
  onSaved,
}: {
  readonly examination: ExaminationInFull;
  /** What a change of the examination is made on. */
  readonly read: Read;
  readonly name: string | undefined;
  readonly members: readonly StaffMember[];
  readonly onHoursChanged: () => void;
  readonly onSaved: (name: string) => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const names = new Intl.ListFormat(language);
  const saving = useOperation();
  const { id, room_hours: held = [], maximum_seconds: seconds } = examination;
  const own = held.find(({ room }) => room === name);
  const [entered, setEntered, discard] = useDraft<EnteredRoom>(
    `room ${id} ${name ?? ""}`,
    {
      name: name ?? "",
      opens: own?.opens_at ?? "",
      closes: own?.closes_at ?? "",
      staff:
        name === undefined
          ? []
          : members
              .filter((member) => isAssigned(member, id, name))
              .map((member) => member.id),
    },
  );
  const { opens, closes, staff } = entered;
  const room = entered.name.trim();
  const others = held.filter((hours) => hours.room !== room);
  // The hours of this room stand last in the change, which a refusal names.
  const at = `/room_hours/${String(others.length)}`;
  const times = words.hoursRule(
    shownWindow(examination.opens_at, examination.closes_at, language),
  );
  const rules = {
    [`${at}/room`]: words.nameRule,
    [NAME_ALONE]: words.nameAloneRule,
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
    // What is entered of a new room would replace what another has.
    const isTaken =
      name === undefined &&
      roomsOf(examination, members, language).some(
        (each) => each.name === room,
      );
    const hasHours = opens !== "" || closes !== "";
    // Nothing holds a room but its hours, its staff, and its candidates.
    const isNameAlone = name === undefined && !hasHours && staff.length === 0;
    const faults = [
      ...(room === "" || isTaken
        ? [`${at}/room`]
        : isNameAlone
          ? [NAME_ALONE]
          : []),
      ...(hasHours && opens === "" ? [`${at}/opens_at`] : []),
      ...(hasHours && closes === "" ? [`${at}/closes_at`] : []),
    ];
    if (faults.length > 0) {
      saving.refuse(...faults);
      return;
    }
    const before = held.find((hours) => hours.room === room);
    if (
      opens !== (before?.opens_at ?? "") ||
      closes !== (before?.closes_at ?? "")
    ) {
      const hours = hasHours
        ? [...others, { room, opens_at: opens, closes_at: closes }]
        : others;
      const isSaved = await saving.send<Examination>(
        "PATCH",
        `/v1/examinations/${id}`,
        {
          body: { room_hours: hours },
          mediaType: "application/merge-patch+json",
          changes: read,
        },
      );
      if (isSaved === undefined) {
        return;
      }
      onHoursChanged();
    }
    for (const { id: member } of watching.filter(
      (each) => isAssigned(each, id, room) !== staff.includes(each.id),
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
              room,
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
    discard();
    onSaved(room);
  };

  return (
    <Form operation={saving} rules={rules} onSubmit={save}>
      {name === undefined ? (
        <TextField
          label={words.name}
          autoComplete="off"
          isRequired
          value={entered.name}
          onChange={(typed) => change({ name: typed })}
          {...errorAt(saving.refusal, rules, `${at}/room`)}
          {...errorAt(saving.refusal, rules, NAME_ALONE)}
        />
      ) : null}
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
                shownEnd(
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
 * What gives the `candidates` of the room `name` of `examination` another,
 * where it is not used after all; `onMoved` is called with that room.
 */
function UnusedRoom({
  examination,
  name,
  candidates,
  onMoved,
}: {
  readonly examination: ExaminationInFull;
  readonly name: string;
  readonly candidates: number;
  readonly onMoved: (to: string) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const say = useToast();
  const moving = useOperation();
  // Nobody could enter in a room that is over.
  const others = roomsOf(examination, [], language).filter(
    (room) => room.name !== name && Date.parse(room.closes_at) > Date.now(),
  );
  const [chosen, setChosen] = useState("");
  const to = others.find((room) => room.name === chosen) ?? others[0];
  if (to === undefined) {
    return null;
  }
  const move = async () => {
    const moved = await moving.send<RoomChanged>(
      "POST",
      `/v1/examinations/${examination.id}/room-change`,
      { body: { from: name, to: to.name } },
    );
    if (moved !== undefined) {
      say(words.moved(moved.value.changed, moved.value.left, name));
      onMoved(to.name);
    }
  };
  return (
    <section className="staff-section">
      <h2>{words.unused}</h2>
      <Select
        label={words.moveTo}
        options={others.map((room) => ({
          value: room.name,
          label: `${room.name}: ${shownHours(room, examination, language)}`,
        }))}
        value={to.name}
        onChange={setChosen}
      />
      <RefusalNotice refusal={moving.refusal} />
      <ConfirmedButton
        label={words.move(candidates)}
        confirmation={{
          title: words.moveTitle(candidates, to.name),
          consequences: words.moveConsequences(to.name, to.candidates),
        }}
        onConfirm={move}
      />
    </section>
  );
}

/**
 * The room `name` of the examination `id`, or a new one, for `me`, who may
 * change the examination; an administrator assigns its staff too. The address
 * names the room whose candidates just came to this one.
 */
export function RoomScreen({
  id,
  name,
  me,
}: {
  readonly id: string;
  readonly name?: string;
  readonly me: Reach;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const say = useToast();
  const navigate = useNavigate();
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
  const cameFrom = useQuery().get("from");
  /** From when the room's candidates came before its hours were changed. */
  const [cameAt, setCameAt] = useState<string>();
  const parent = { to: `${path}/rooms`, title: words.title };
  const title = name ?? words.add;
  if (examination === undefined || (assignsStaff && !members.isRead)) {
    return (
      <UnreadPage
        title={title}
        parent={parent}
        refusal={refusal ?? members.refusal}
      />
    );
  }
  const candidates =
    examination.rooms.find((room) => room.name === name)?.entries ?? 0;
  const { opens_at: opens } = hoursOf(examination, name ?? null);
  return (
    <Page
      title={title}
      parent={parent}
      lead={
        name === undefined ? undefined : (
          <p>
            <Link to={`${path}/candidates`}>
              {words.candidates(candidates)}
            </Link>
          </p>
        )
      }
    >
      {name === undefined ||
      (cameAt === undefined && cameFrom === null) ? null : (
        <Notice>
          <p>
            {cameAt === undefined
              ? words.printedElsewhere(cameFrom ?? "")
              : words.printedBefore(cameAt)}
          </p>
          <ActionLink
            to={`${path}/access-codes?${new URLSearchParams({ room: name }).toString()}`}
          >
            {words.printAgain(candidates)}
          </ActionLink>
        </Notice>
      )}
      <RoomForm
        examination={examination}
        read={{ tag, renew }}
        name={name}
        members={byName(
          members.entries,
          (member) => staffMemberName(member, strings),
          language,
        )}
        onHoursChanged={() => {
          if (candidates > 0 && examination.state === "published") {
            setCameAt((before) => before ?? shownClock(opens, language));
          }
          reload();
        }}
        onSaved={(saved) => {
          say(strings.saved);
          if (name === undefined) {
            navigate(`${path}/rooms/${encodeURIComponent(saved)}`);
            return;
          }
          members.reload();
        }}
      />
      {name === undefined || candidates === 0 ? null : (
        <UnusedRoom
          examination={examination}
          name={name}
          candidates={candidates}
          onMoved={(to) => {
            navigate(
              `${path}/rooms/${encodeURIComponent(to)}?${new URLSearchParams({ from: name }).toString()}`,
            );
          }}
        />
      )}
    </Page>
  );
}
