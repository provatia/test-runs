/**
 * The search of the item bank: by the words of a title, and of questions by
 * their topic and their kind.
 */
import type { ContentKind, QuestionKind } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { Select } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";
import { SearchField } from "./search-field.tsx";
import { useTopics } from "./topics.ts";

/** What is sought, each member empty for anything. */
export interface Sought {
  readonly title: string;
  readonly topic: string;
  readonly question_kind: QuestionKind | "";
}

/** Anything. */
export const ANYTHING: Sought = { title: "", topic: "", question_kind: "" };

/** Whether `sought` is of questions alone. */
export function isOfQuestions({ topic, question_kind }: Sought): boolean {
  return topic !== "" || question_kind !== "";
}

/** The path that lists the content of the kind `kind` that `sought` names. */
export function contentPath(kind: ContentKind, sought: Sought): string {
  const given = Object.entries(sought).filter(([, value]) => value !== "");
  return `/v1/content?${new URLSearchParams([["kind", kind], ...given]).toString()}`;
}

/** The search, which gives `onSearch` what is sought, from `initial` on. */
export function ContentSearch({
  initial = ANYTHING,
  onSearch,
}: {
  readonly initial?: Sought;
  readonly onSearch: (sought: Sought) => void;
}): ReactNode {
  const { content: words } = useStrings();
  const topics = useTopics();
  const [sought, setSought] = useState(initial);
  const seek = (changed: Partial<Sought>) => {
    const next = { ...sought, ...changed };
    setSought(next);
    onSearch(next);
  };
  return (
    <SearchField
      label={words.titleContains}
      onSearch={(title) => {
        seek({ title });
      }}
    >
      {topics.length === 0 ? null : (
        <Select<string>
          label={words.topic}
          options={[
            { value: "", label: words.everyTopic },
            ...topics.map((topic) => ({ value: topic, label: topic })),
          ]}
          value={sought.topic}
          onChange={(topic) => {
            seek({ topic });
          }}
        />
      )}
      <Select<Sought["question_kind"]>
        label={words.questionKind}
        options={[
          { value: "", label: words.everyKind },
          ...(
            Object.entries(words.questionKinds) as [QuestionKind, string][]
          ).map(([value, label]) => ({ value, label })),
        ]}
        value={sought.question_kind}
        onChange={(question_kind) => {
          seek({ question_kind });
        }}
      />
    </SearchField>
  );
}
