/**
 * The topic a question is filed under, which it has beside its versions: its
 * field, the request that states it, and the form that changes it.
 */
import type { Content } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { Changing } from "../../api/loading.ts";
import { type Operation, useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import { Button, TextField } from "../../components/index.ts";
import { Form, useEntered } from "../../forms/form.tsx";
import { useTopics } from "../../lists/topics.ts";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { useToast } from "../../toast.tsx";

/** The most characters a topic has. */
const MAX_CHARACTERS = 100;

/** Whether `topic` is longer than a topic may be. */
export function isTooLong(topic: string): boolean {
  return Array.from(topic.trim()).length > MAX_CHARACTERS;
}

/** The field of a topic, which offers those in use. */
export function TopicField({
  value,
  errorMessage,
  onChange,
}: {
  readonly value: string;
  readonly errorMessage?: string | undefined;
  readonly onChange: (topic: string) => void;
}): ReactNode {
  const { content } = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  return (
    <TextField
      label={content.topic}
      description={words.topicDescription}
      name="topic"
      autoComplete="off"
      suggestions={useTopics()}
      value={value}
      onChange={onChange}
      {...(errorMessage === undefined ? {} : { errorMessage })}
    />
  );
}

/** The topic that `entered` states to the API, `null` for none. */
function statedIn(entered: string): string | null {
  return entered.trim() === "" ? null : entered.trim();
}

/**
 * Files the item `id`, just stored, under `topic`, or under none where that is
 * empty, with `operation`; resolves with whether it is.
 */
export async function fileUnder(
  operation: Operation,
  id: string,
  topic: string,
): Promise<boolean> {
  const path = `/v1/content/${id}`;
  const read = await operation.send<Content>("GET", path);
  const filed =
    read &&
    (await operation.send<Content>("PATCH", path, {
      body: { topic: statedIn(topic) },
      mediaType: "application/merge-patch+json",
      changes: { tag: read.tag, renew: () => Promise.resolve() },
    }));
  return filed !== undefined;
}

/** The form that changes the topic of the question `question`. */
export function TopicForm({
  question,
  read,
  onChanged,
}: { readonly question: Content } & Pick<
  Changing<Content>,
  "read" | "onChanged"
>): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const rules = { ...words.topicRules, ...strings.problems };
  const say = useToast();
  const saving = useOperation();
  const [topic, setTopic, changed] = useEntered(question.topic ?? "");
  const save = async () => {
    const saved = await saving.send<Content>(
      "PATCH",
      `/v1/content/${question.id}`,
      {
        body: { topic: statedIn(topic) },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (saved !== undefined) {
      say(strings.saved);
      onChanged(saved.value, saved.tag);
    }
  };
  return (
    <section className="staff-form">
      <Form operation={saving} rules={rules} onSubmit={save}>
        <TopicField
          value={topic}
          errorMessage={
            errorAt(saving.refusal, rules, "/topic", changed).errorMessage
          }
          onChange={setTopic}
        />
        <Button type="submit">{strings.save}</Button>
      </Form>
    </section>
  );
}
