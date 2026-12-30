/**
 * Recording what happened to an entry, or to everybody in a room or in the
 * examination: an incident, which nothing changes or deletes afterwards.
 */
import type { ReactNode } from "react";

import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  DateTimeField,
  Select,
  TextField,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { Details, Form } from "../../../forms/form.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useStableCallback } from "../../../stable-callback.ts";
import { useToast } from "../../../toast.tsx";

/** The lines the text of an incident starts with. */
const TEXT_LINES = 3;

/** The pointer of the room in the request. */
const ROOM = "/room";

/** To whom something happened, where it was not one candidate. */
export interface Several {
  /** Their room, or `""` for the whole examination or for none chosen yet. */
  readonly room: string;
  /** What the staff member chooses from, if there is more than one. */
  readonly choices: readonly {
    readonly value: string;
    readonly label: string;
  }[];
  readonly onChoose: (room: string) => void;
  /** Whether they are assigned to rooms, and so record it of one of them. */
  readonly isOfRooms: boolean;
}

/** An incident as it is entered. */
interface EnteredIncident {
  readonly text: string;
  /** When it occurred, as a date and time field gives it; empty for now. */
  readonly occurredAt: string;
}

/** An incident of which nothing is entered. */
const NO_INCIDENT: EnteredIncident = {
  text: "",
  occurredAt: "",
};

/** The request that records `incident`, without what was left empty. */
function requestOf({ text, occurredAt }: EnteredIncident): object {
  return {
    text,
    ...(occurredAt === "" ? {} : { occurred_at: occurredAt }),
  };
}

/**
 * The form that records an incident of what is at `path` in the API: of the
 * entry there, or, of the examination there, of `several`.
 */
export function IncidentForm({
  path,
  several,
  onRecorded,
}: {
  readonly path: string;
  readonly several?: Several;
  readonly onRecorded: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().incidents;
  const { rules } = words;
  const say = useToast();
  const recording = useOperation();
  const [incident, setIncident] = useDraft(`incident ${path}`, NO_INCIDENT);
  const { refusal } = recording;
  const change = (given: Partial<EnteredIncident>) => {
    setIncident((before) => ({ ...before, ...given }));
  };
  /** Empties the form of `sent`, unless it was changed meanwhile. */
  const empty = useStableCallback((sent: EnteredIncident) => {
    if (incident === sent) {
      setIncident(NO_INCIDENT);
    }
  });
  const record = async () => {
    const room = several?.room ?? "";
    if (room === "" && several?.isOfRooms === true) {
      recording.refuse(ROOM);
      return;
    }
    const made = await recording.send("POST", `${path}/incidents`, {
      body: { ...requestOf(incident), ...(room === "" ? {} : { room }) },
    });
    if (made !== undefined) {
      say(words.recorded);
      empty(incident);
      onRecorded();
    }
  };
  return (
    <Form operation={recording} rules={rules} onSubmit={record}>
      {several === undefined || several.choices.length < 2 ? null : (
        <Select
          label={words.whom}
          options={several.choices}
          value={several.room}
          onChange={several.onChoose}
          {...errorAt(refusal, rules, ROOM)}
        />
      )}
      <TextField
        label={words.text}
        description={
          several === undefined ? words.purpose : words.purposeOfSeveral
        }
        name="text"
        lines={TEXT_LINES}
        isRequired
        value={incident.text}
        onChange={(text) => change({ text })}
        {...errorAt(refusal, rules, "/text")}
      />
      <Details
        refusal={refusal}
        label={words.more}
        isFilled={incident.occurredAt !== ""}
      >
        <DateTimeField
          label={words.occurredAt}
          partLabels={strings.time.parts}
          description={words.occurredAtDescription}
          value={incident.occurredAt}
          onChange={(occurredAt) => change({ occurredAt })}
          {...errorAt(refusal, rules, "/occurred_at")}
        />
      </Details>
      <Button
        type="submit"
        variant={several === undefined ? "secondary" : "primary"}
      >
        {words.record}
      </Button>
    </Form>
  );
}
