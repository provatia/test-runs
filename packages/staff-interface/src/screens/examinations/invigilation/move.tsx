/**
 * Moving an entry to another examination, as a candidate taken ill to a
 * make-up examination, with the reason: the entry is withdrawn, and the
 * other examination has an entry of the candidate that has made no attempt.
 */
import type {
  Entry,
  ListedExamination,
  MovedEntry,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useEvery, useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Select, TextField } from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { examinationChoice } from "../../../shown/examination-choice.ts";
import { useToast } from "../../../toast.tsx";
import { nameOf } from "./observation.ts";

/** The lines the reason starts with. */
const REASON_LINES = 3;

/** The move of the entry `entry` of the examination `id`. */
export function MoveEntryScreen({
  id,
  entry,
}: {
  readonly id: string;
  readonly entry: string;
}): ReactNode {
  const words = examinationsStrings.useStrings().moves;
  const language = useLanguage();
  const say = useToast();
  const navigate = useNavigate();
  const moving = useOperation();
  const path = `/v1/examinations/${id}/entries/${entry}`;
  const held = useLoaded<Entry>(path);
  const drafts = useEvery<ListedExamination>("/v1/examinations?state=draft");
  const published = useEvery<ListedExamination>(
    "/v1/examinations?state=published",
  );
  const [to, setTo] = useState("");
  const [reason, setReason] = useState("");
  const parent = {
    to: `/examinations/${id}/invigilation/${entry}`,
    title: held.value === undefined ? words.candidate : nameOf(held.value),
  };
  if (held.value === undefined) {
    return (
      <UnreadPage title={words.title} parent={parent} refusal={held.refusal} />
    );
  }
  const name = nameOf(held.value);
  const others = [...drafts.entries, ...published.entries].filter(
    (examination) => examination.id !== id,
  );
  return (
    <Page title={words.title} heading={words.heading(name)} parent={parent}>
      <p>{words.purpose}</p>
      <RefusalNotice refusal={drafts.refusal ?? published.refusal} />
      <Form
        operation={moving}
        rules={words.rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void moving
            .send<MovedEntry>("POST", `${path}/move`, {
              body: { examination: to, reason },
            })
            .then((moved) => {
              if (moved !== undefined) {
                say(words.moved(name));
                navigate(`/examinations/${id}/invigilation`);
              }
            });
        }}
      >
        <Select
          label={words.to}
          {...(drafts.isRead && published.isRead && others.length === 0
            ? { description: words.noneToMoveTo }
            : {})}
          options={[
            { value: "", label: words.choose },
            ...others.map((examination) =>
              examinationChoice(examination, language),
            ),
          ]}
          value={to}
          onChange={setTo}
          {...errorAt(moving.refusal, words.rules, "/examination")}
        />
        <TextField
          label={words.reason}
          description={words.reasonDescription}
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={setReason}
          {...errorAt(moving.refusal, words.rules, "/reason")}
        />
        <Button type="submit" variant="primary">
          {words.move(name)}
        </Button>
      </Form>
    </Page>
  );
}
