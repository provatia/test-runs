/** The field of a room: one of those an examination has, or another typed. */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Select, TextField } from "../../../components/index.ts";
import { asSeen } from "../../../language/entered-text.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { roomChoices } from "./rooms.ts";

/** A room as it is chosen, or typed as another, which it is where `isOther`. */
export interface ChosenRoom {
  readonly room: string;
  readonly isOther: boolean;
}

/** No room, as the field begins. */
export const NO_ROOM: ChosenRoom = { room: "", isOther: false };

/**
 * The room `chosen` names, `null` for none, and `undefined` where another is
 * to be typed and is not.
 */
export function roomIn({
  room,
  isOther,
}: ChosenRoom): string | null | undefined {
  const name = asSeen(room);
  return name !== "" ? name : isOther ? undefined : null;
}

/** What the field says. */
interface RoomWords {
  readonly room: string;
  /** Of the field as long as the examination has no room to choose. */
  readonly roomDescription: string;
  readonly noRoom: string;
  readonly otherRoom: string;
}

/** The choice of a room that the examination does not have. */
const OTHER_ROOM = "other";

/** What stands before a room among the choices, none of which is a room. */
const ROOM = "room ";

/**
 * The field of the room `chosen`, of those of `examination`, each with its
 * hours where one has its own, or another typed; typed alone while there are
 * none.
 */
export function RoomField({
  words,
  examination,
  chosen,
  onChange,
  errorMessage,
}: {
  readonly words: RoomWords;
  /** Not given where it cannot be read. */
  readonly examination: ExaminationInFull | undefined;
  readonly chosen: ChosenRoom;
  readonly onChange: (chosen: ChosenRoom) => void;
  readonly errorMessage?: string;
}): ReactNode {
  const language = useLanguage();
  const { room } = chosen;
  const rooms =
    examination === undefined ? [] : roomChoices(examination, language);
  // One given since the examination was read is among none of its rooms.
  const isOther =
    chosen.isOther || (room !== "" && !rooms.some(({ name }) => name === room));
  const error = errorMessage === undefined ? {} : { errorMessage };
  if (rooms.length === 0) {
    return (
      <TextField
        label={words.room}
        description={words.roomDescription}
        autoComplete="off"
        value={room}
        onChange={(typed) => onChange({ room: typed, isOther: false })}
        {...error}
      />
    );
  }
  return (
    <>
      <Select
        label={words.room}
        options={[
          { value: "", label: words.noRoom },
          ...rooms.map(({ name, label }) => ({ value: ROOM + name, label })),
          { value: OTHER_ROOM, label: words.otherRoom },
        ]}
        value={isOther ? OTHER_ROOM : room === "" ? "" : ROOM + room}
        onChange={(value) => {
          onChange({
            room: value.startsWith(ROOM) ? value.slice(ROOM.length) : "",
            isOther: value === OTHER_ROOM,
          });
        }}
        {...(isOther ? {} : error)}
      />
      {isOther ? (
        <TextField
          label={words.otherRoom}
          autoComplete="off"
          isRequired
          value={room}
          onChange={(typed) => onChange({ room: typed, isOther: true })}
          {...error}
        />
      ) : null}
    </>
  );
}
