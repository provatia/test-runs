/**
 * The candidates of an examination who have no room, or those of a room that
 * is not used after all, divided among its other rooms: a number for each,
 * filled in evenly until it is typed, and given to all of them at once or to
 * none. Those who have begun stay where they are.
 */
import "./rooms.css";
import type {
  ExaminationInFull,
  RoomsChanged,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  Highlight,
  Row,
  Rows,
  TextField,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { Form } from "../../../forms/form.tsx";
import { measuredAs } from "../../../in-place.ts";
import { enteredNumber } from "../../../language/entered-number.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate, useQuery } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { printedQuery } from "./printed-before.tsx";
import {
  entriesIn,
  haveHours,
  isStarting,
  roomsOf,
  sharesOf,
  shownHours,
} from "./rooms.ts";

const footRef = measuredAs("--staff-foot");

/** What is typed for rooms, by their names, the last typed last. */
type Typed = readonly (readonly [room: string, typed: string])[];

/** Nothing typed yet. */
const NOTHING: Typed = [];

/**
 * How many candidates `typed` gives a room, where an empty field gives it
 * none, or `undefined` for what is no number.
 */
function numberIn(typed: string): number | undefined {
  const entered = enteredNumber(typed);
  return entered === "" ? 0 : typeof entered === "number" ? entered : undefined;
}

/**
 * The division of the examination `id`, of whose candidates the address names
 * the room, or none.
 */
export function RoomDivision({ id }: { readonly id: string }): ReactNode {
  const words = examinationsStrings.useStrings().rooms;
  const language = useLanguage();
  const say = useToast();
  const navigate = useNavigate();
  const from = useQuery().get("from") ?? undefined;
  const path = `/examinations/${id}`;
  const {
    value: examination,
    tag,
    refusal,
    renew,
  } = useLoaded<ExaminationInFull>(`/v1${path}`);
  const dividing = useOperation();
  const [typed, setTyped, discard] = useDraft<Typed>(
    `division ${id} ${from ?? ""}`,
    NOTHING,
  );
  const title = from === undefined ? words.division : words.divisionOf(from);
  const parent = { to: `${path}/rooms`, title: words.title };
  if (examination === undefined) {
    return <UnreadPage title={title} parent={parent} refusal={refusal} />;
  }
  const { entries, without_attempt: count } = entriesIn(examination, from);
  const rooms =
    examination.state === "closed"
      ? []
      : roomsOf(examination, [], language).filter(
          (room) => room.name !== from && isStarting(room),
        );
  const said =
    entries === count ? null : <p>{words.begun(entries - count, from)}</p>;
  if (count === 0 || rooms.length === 0) {
    return (
      <Page title={title} parent={parent} lead={said}>
        <p>{count === 0 ? words.nobodyLeft : words.noRoomLeft}</p>
      </Page>
    );
  }

  // A room typed for may be over since, or have gone.
  const entered = typed.filter(([room]) =>
    rooms.some(({ name }) => name === room),
  );
  const texts = new Map(entered);
  const shares = sharesOf(
    count,
    rooms,
    new Map(entered.map(([room, text]) => [room, numberIn(text) ?? 0])),
  );
  const placed = shares.reduce((sum, share) => sum + share, 0);
  /** Where the number of the room at `place` is refused. */
  const at = (place: number) => `/to/${String(place)}/entries`;
  const rules = {
    ...Object.fromEntries(
      rooms.map((_, place) => [at(place), words.shareRule(count)]),
    ),
    too_few_entries: words.tooFewLeft,
  };

  const divide = async () => {
    const last = entered.at(-1)?.[0];
    const faults = rooms.flatMap(({ name }, place) =>
      numberIn(texts.get(name) ?? "") === undefined ||
      (placed > count && name === last)
        ? [at(place)]
        : [],
    );
    if (faults.length > 0) {
      dividing.refuse(...faults);
      return;
    }
    const divided = await dividing.send<RoomsChanged>(
      "POST",
      `/v1${path}/room-change`,
      {
        body: {
          from: from ?? null,
          to: rooms.flatMap(({ name }, place) => {
            const { [place]: share = 0 } = shares;
            return share === 0 ? [] : [{ room: name, entries: share }];
          }),
        },
        // A room that a colleague has renamed meanwhile is given to nobody,
        // and whoever they have divided is counted no more.
        changes: { tag, renew },
      },
    );
    if (divided !== undefined) {
      discard();
      // What was sent, since a division repeated after its answer was lost
      // changes nobody.
      say(words.divided(placed, divided.value.left, from));
      navigate(
        `${parent.to}${examination.state === "published" ? printedQuery(from ?? "") : ""}`,
      );
    }
  };

  const areTimed = haveHours(examination);
  return (
    <Page
      title={title}
      parent={parent}
      lead={
        <>
          <p>{words.inOrder(count)}</p>
          {said}
        </>
      }
    >
      <Form
        operation={dividing}
        rules={rules}
        layout="section"
        onSubmit={divide}
      >
        <Rows label={words.title} rows={rooms} rowKey={({ name }) => name}>
          {(room) => {
            const place = rooms.indexOf(room);
            return (
              <Row
                title={room.name}
                actions={
                  <TextField
                    label={words.shareOf(room.name)}
                    isLabelHidden
                    inputMode="numeric"
                    autoComplete="off"
                    value={texts.get(room.name) ?? String(shares[place])}
                    onChange={(text) => {
                      setTyped((before) => [
                        ...before.filter(([name]) => name !== room.name),
                        [room.name, text],
                      ]);
                    }}
                    {...errorAt(dividing.refusal, rules, at(place))}
                  />
                }
              >
                {words.there(room.candidates)}
                {areTimed
                  ? `, ${shownHours(room, examination, language)}`
                  : null}
              </Row>
            );
          }}
        </Rows>
        <div ref={footRef} className="staff-division-foot">
          <p role="status">
            {placed > count ? (
              <Highlight>{words.tooMany(placed - count)}</Highlight>
            ) : placed < count ? (
              <Highlight>{words.stay(count - placed, from)}</Highlight>
            ) : (
              words.everyonePlaced
            )}
          </p>
          <Button variant="primary" type="submit" isDisabled={placed === 0}>
            {words.divide(placed)}
          </Button>
        </div>
      </Form>
    </Page>
  );
}
