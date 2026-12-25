/**
 * The screen of a retention an administrator gives their organisation: how
 * long something is kept, given, changed, or taken away.
 */
import type { Organization } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useChanging, useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import { Button, headingAfter, TextField } from "../../components/index.ts";
import { Form, onceSent } from "../../forms/form.tsx";
import { enteredNumber } from "../../language/entered-number.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useToast } from "../../toast.tsx";

/** What the screen says of the retention. */
interface RetentionWords {
  readonly title: string;
  /** The name of the field of its days, what it says of them, and the rule. */
  readonly retention: string;
  readonly retentionDescription: string;
  readonly retentionRule: string;
  /** The button that gives a first retention. */
  readonly turnOn: string;
  /** The heading above the way to take it away. */
  readonly turnOff: string;
  /** What is said once it is taken away. */
  readonly turnedOff: string;
}

/**
 * The screen of the retention `member` of the organisation, in `words`,
 * under what `lead` says of the organisation. `turnOff` draws the control
 * that takes the retention away, and `onSaved` learns of each change.
 */
export function RetentionScreen({
  member,
  words,
  lead,
  turnOff,
  onSaved,
}: {
  readonly member: "photo_retention_days" | "examination_retention_days";
  readonly words: RetentionWords;
  readonly lead: (organization: Organization) => ReactNode;
  readonly turnOff: (onTurnedOff: () => void) => ReactNode;
  readonly onSaved?: (organization: Organization) => void;
}): ReactNode {
  const strings = useStrings();
  const say = useToast();
  const loaded = useLoaded<Organization>("/v1/organization");
  const saving = useOperation();
  const { value: organization, read, onChanged } = useChanging(loaded);
  const [days, setDays] = useState<string>();
  const parent = { to: "/settings", title: strings.areas.settings };
  if (organization === undefined) {
    return (
      <UnreadPage
        title={words.title}
        parent={parent}
        refusal={loaded.refusal}
      />
    );
  }
  const held = organization[member];
  const pointer = `/${member}`;
  const rules = { [pointer]: words.retentionRule };

  const change = async (retention: number | string | null) => {
    const focusAfter = headingAfter();
    const saved = await saving.send<Organization>("PATCH", "/v1/organization", {
      body: { [member]: retention },
      mediaType: "application/merge-patch+json",
      changes: read,
    });
    if (saved === undefined) {
      return;
    }
    onChanged(saved.value, saved.tag);
    setDays(onceSent<string | undefined>(days, undefined));
    if (saved.value[member] === null) {
      // The control that took it away goes with it.
      focusAfter({ preventScroll: true });
    }
    say(saved.value[member] === null ? words.turnedOff : strings.saved);
    onSaved?.(saved.value);
  };

  return (
    <Page title={words.title} parent={parent} lead={lead(organization)}>
      <section className="staff-form">
        <Form
          operation={saving}
          rules={rules}
          onSubmit={() => {
            // The operation shows a refusal, and never rejects.
            void change(enteredNumber(days ?? String(held ?? "")));
          }}
        >
          <TextField
            label={words.retention}
            description={words.retentionDescription}
            name={member}
            inputMode="numeric"
            autoComplete="off"
            isRequired
            value={days ?? (held === null ? "" : String(held))}
            onChange={setDays}
            {...errorAt(saving.refusal, rules, pointer)}
          />
          <Button variant="primary" type="submit">
            {held === null ? words.turnOn : strings.save}
          </Button>
        </Form>
      </section>
      {held === null ? null : (
        <section className="staff-section">
          <h2>{words.turnOff}</h2>
          {turnOff(() => {
            // The operation shows a refusal, and never rejects.
            void change(null);
          })}
        </section>
      )}
    </Page>
  );
}
