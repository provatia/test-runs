/**
 * The publication of a draft examination, whose button names for how many
 * candidates, with the credentials of the CAT engines of a test with
 * adaptive sections once the kernel asks for them, and what the kernel
 * finds that keeps the test from being delivered. While the draft has no
 * candidate, the button stands second to adding them. A draft that shares
 * questions with another examination is published once the staff member
 * confirms it, having been told which.
 */
import type { Examination, ExaminationInFull } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { flushSync } from "react-dom";

import { Diagnostics } from "../../api/diagnostics.tsx";
import { useOperation } from "../../api/operation.ts";
import { Button, Dialog } from "../../components/index.ts";
import {
  type CatEngine,
  CatEngineFields,
  engineMembers,
  engineRules,
  lacksEngines,
} from "../../forms/cat-engines.tsx";
import { Form } from "../../forms/form.tsx";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { FixedByPublication } from "./settings/fixed.tsx";
import { SharedItems } from "./shared-items.tsx";

/** What publishes `examination`. */
export function Publication({
  examination,
  onPublished,
}: {
  readonly examination: ExaminationInFull;
  readonly onPublished: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const publishing = useOperation();
  const [engines, setEngines] = useState<readonly CatEngine[]>([]);
  const [asking, setAsking] = useState(false);
  const shared = examination.shared_items ?? [];
  const isForNobody = examination.entries === 0;
  const { refusal } = publishing;
  const rules = engineRules(engines, strings);

  const publish = async () => {
    const published = await publishing.send<Examination>(
      "POST",
      `/v1/examinations/${examination.id}/publication`,
      engines.length === 0 ? {} : { body: engineMembers(engines) },
    );
    if (published !== undefined) {
      onPublished();
    }
  };

  return (
    <>
      {isForNobody ? (
        <p>{words.publicationBeforeCandidates}</p>
      ) : (
        <p className="staff-said">{words.publicationPurpose}</p>
      )}
      <FixedByPublication examination={examination} />
      <Form
        operation={publishing}
        rules={rules}
        onSubmit={() => {
          if (shared.length > 0) {
            setAsking(true);
            return;
          }
          // The operation shows a refusal, and never rejects.
          void publish();
        }}
      >
        {engines.length > 0 || lacksEngines(refusal) ? (
          <CatEngineFields
            engines={engines}
            rules={rules}
            refusal={refusal}
            onChange={setEngines}
          />
        ) : null}
        <Button variant={isForNobody ? "secondary" : "primary"} type="submit">
          {words.publish(examination.entries)}
        </Button>
      </Form>
      <Diagnostics entries={refusal?.problem?.errors ?? []} />
      {asking ? (
        <Dialog
          title={words.publishTitle(examination.title)}
          confirmLabel={words.publish(examination.entries)}
          onConfirm={() => {
            // The focus is back on the button before the publication starts.
            flushSync(() => {
              setAsking(false);
            });
            // The operation shows a refusal, and never rejects.
            void publish();
          }}
          cancelLabel={strings.cancel}
          onCancel={() => {
            setAsking(false);
          }}
        >
          <SharedItems shared={shared} />
        </Dialog>
      ) : null}
    </>
  );
}
