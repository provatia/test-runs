/**
 * Recording what happened to an entry: an incident, which nothing changes
 * or deletes afterwards.
 */
import { type ReactNode, useState } from "react";

import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  DateTimeField,
  TextField,
  useStableCallback,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { Details, Form } from "../../../forms/form.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { useToast } from "../../../toast.tsx";

/** The lines the text of an incident starts with. */
const TEXT_LINES = 3;

/** An incident as it is entered. */
interface EnteredIncident {
  readonly text: string;
  /** When it occurred: `null` half entered, `undefined` for now. */
  readonly occurredAt: string | null | undefined;
}

/** An incident of which nothing is entered. */
const NO_INCIDENT: EnteredIncident = {
  text: "",
  occurredAt: undefined,
};

/** The request that records `incident`, without what was left empty. */
function requestOf({ text, occurredAt }: EnteredIncident): object {
  return {
    text,
    ...(occurredAt == null ? {} : { occurred_at: occurredAt }),
  };
}

/** The form that records an incident of the entry at `path` in the API. */
export function IncidentForm({
  path,
  onRecorded,
}: {
  readonly path: string;
  readonly onRecorded: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().incidents;
  const { rules } = words;
  const say = useToast();
  const recording = useOperation();
  const [incident, setIncident] = useDraft(`incident ${path}`, NO_INCIDENT);
  // The date and time field holds what is typed in it.
  const [records, setRecords] = useState(0);
  const { refusal } = recording;
  const change = (given: Partial<EnteredIncident>) => {
    setIncident((before) => ({ ...before, ...given }));
  };
  /** Empties the form of `sent`, unless it was changed meanwhile. */
  const empty = useStableCallback((sent: EnteredIncident) => {
    if (incident === sent) {
      setIncident(NO_INCIDENT);
      setRecords((count) => count + 1);
    }
  });
  const record = async () => {
    if (incident.occurredAt === null) {
      recording.refuse("/occurred_at");
      return;
    }
    const made = await recording.send("POST", `${path}/incidents`, {
      body: requestOf(incident),
    });
    if (made !== undefined) {
      say(words.recorded);
      empty(incident);
      onRecorded();
    }
  };
  return (
    <section className="staff-section">
      <h2>{words.recordHeading}</h2>
      <Form
        operation={recording}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void record();
        }}
      >
        <TextField
          label={words.text}
          description={words.purpose}
          name="text"
          lines={TEXT_LINES}
          isRequired
          value={incident.text}
          onChange={(text) => {
            change({ text });
          }}
          {...errorAt(refusal, rules, "/text")}
        />
        <Details
          refusal={refusal}
          label={words.more}
          isFilled={typeof incident.occurredAt === "string"}
        >
          <DateTimeField
            key={records}
            {...(typeof incident.occurredAt === "string"
              ? { defaultValue: incident.occurredAt }
              : {})}
            label={words.occurredAt}
            partLabels={strings.time.parts}
            description={words.occurredAtDescription}
            onChange={(occurredAt) => {
              change({ occurredAt });
            }}
            {...errorAt(refusal, rules, "/occurred_at")}
          />
        </Details>
        <Button type="submit">{words.record}</Button>
      </Form>
    </section>
  );
}
