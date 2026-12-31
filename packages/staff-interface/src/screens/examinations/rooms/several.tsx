/**
 * The times of several rooms of an examination, such as those of one session:
 * entered once, and given to every room ticked, or to none.
 */
import "./rooms.css";
import type { Examination, ExaminationInFull } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  CheckboxGroup,
  DateTimeField,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { Form } from "../../../forms/form.tsx";
import { measuredAs } from "../../../in-place.ts";
import { SearchField } from "../../../lists/search-field.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { shownWindow } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import { holding } from "../filtered.ts";
import { printedQuery } from "./printed-before.tsx";
import { given, type Room, roomsOf, shownHours } from "./rooms.ts";

const footRef = measuredAs("--staff-foot");

interface EnteredTimes {
  /** As a date and time field gives them. */
  readonly opens: string;
  readonly closes: string;
  /** The names of the rooms ticked. */
  readonly rooms: readonly string[];
}

const NOTHING: EnteredTimes = { opens: "", closes: "", rooms: [] };

const nameOf = ({ name }: Room) => name;

/** The times of several rooms of the examination `id`. */
export function TimesOfRooms({ id }: { readonly id: string }): ReactNode {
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
    renew,
  } = useLoaded<ExaminationInFull>(`/v1${path}`);
  const saving = useOperation();
  const [entered, setEntered, discard] = useDraft(`times ${id}`, NOTHING);
  const [sought, setSought] = useState("");
  const parent = { to: `${path}/rooms`, title: words.title };
  if (examination === undefined) {
    return (
      <UnreadPage title={words.several} parent={parent} refusal={refusal} />
    );
  }
  const { opens, closes } = entered;
  const rooms = roomsOf(examination, [], language);
  const found = holding(rooms, nameOf, sought);
  // A room ticked may have gone, or have another name, since.
  const ticked = rooms.filter(({ name }) => entered.rooms.includes(name));
  const enter = (some: Partial<EnteredTimes>) => {
    setEntered((before) => ({ ...before, ...some }));
  };
  const rule = words.hoursRule(
    shownWindow(examination.opens_at, examination.closes_at, language),
  );
  const places = examination.rooms.flatMap(({ name }, place) =>
    entered.rooms.includes(name) ? [`/rooms/${String(place)}`] : [],
  );
  const rules = Object.fromEntries(
    places.flatMap((place) => [
      [`${place}/opens_at`, rule],
      [`${place}/closes_at`, rule],
    ]),
  );
  // Every room ticked is given the same, so the first is refused with them.
  const [at = ""] = places;

  const save = async () => {
    const faults = [
      ...(opens === "" ? [`${at}/opens_at`] : []),
      ...(closes === "" ? [`${at}/closes_at`] : []),
    ];
    if (faults.length > 0) {
      saving.refuse(...faults);
      return;
    }
    const saved = await saving.send<Examination>("PATCH", `/v1${path}`, {
      body: {
        rooms: examination.rooms.map((room) =>
          given(
            entered.rooms.includes(room.name)
              ? { ...room, opens_at: opens, closes_at: closes }
              : room,
          ),
        ),
      },
      mediaType: "application/merge-patch+json",
      changes: { value: examination, tag, renew },
    });
    if (saved !== undefined) {
      discard();
      say(strings.saved);
      const isPrinted =
        examination.state === "published" &&
        ticked.some(({ candidates }) => candidates > 0);
      navigate(
        `${parent.to}${isPrinted ? printedQuery(words.formerTimes) : ""}`,
      );
    }
  };

  return (
    <Page
      title={words.several}
      parent={parent}
      lead={<p>{words.severalPurpose}</p>}
    >
      <Form operation={saving} rules={rules} layout="section" onSubmit={save}>
        <div className="staff-room-hours">
          <DateTimeField
            label={words.opens}
            partLabels={strings.time.parts}
            value={opens}
            onChange={(instant) => enter({ opens: instant })}
            {...errorAt(saving.refusal, rules, `${at}/opens_at`)}
          />
          <DateTimeField
            label={words.closes}
            partLabels={strings.time.parts}
            value={closes}
            onChange={(instant) => enter({ closes: instant })}
            {...errorAt(saving.refusal, rules, `${at}/closes_at`)}
          />
        </div>
        {rooms.length < 10 ? null : (
          <SearchField label={words.find} onSearch={setSought} />
        )}
        <p role="status">{found.length === 0 ? words.noneFound : null}</p>
        <CheckboxGroup
          label={words.title}
          options={rooms
            .filter((room) => found.includes(room) || ticked.includes(room))
            .map((room) => ({
              value: room.name,
              label: room.name,
              description: `${words.candidates(room.candidates)}, ${
                room.isTimed
                  ? shownHours(room, examination, language)
                  : words.untimed
              }`,
            }))}
          value={entered.rooms}
          onChange={(chosen) => enter({ rooms: chosen })}
        />
        <div ref={footRef} className="staff-rooms-foot">
          {found.every((room) => ticked.includes(room)) ? (
            <span />
          ) : (
            <Button
              variant="text"
              onPress={() => {
                enter({ rooms: [...ticked, ...found].map(nameOf) });
              }}
            >
              {words.chooseAll(found.length)}
            </Button>
          )}
          <Button
            variant="primary"
            type="submit"
            isDisabled={ticked.length === 0}
          >
            {words.setTimes(ticked.length)}
          </Button>
        </div>
      </Form>
    </Page>
  );
}
