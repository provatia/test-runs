/** What is to be known of a question in a list: its kinds, and its topic. */
import type { ListedContent } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useKindNames } from "./kind-names.ts";

/** The note of `question`, after `lead`, and of what `children` say besides. */
export function QuestionNote({
  lead,
  question: { question_kinds: kinds = [], topic },
  children,
}: {
  readonly lead?: string | undefined;
  readonly question: Pick<ListedContent, "question_kinds" | "topic">;
  readonly children?: string | undefined;
}): ReactNode {
  const namesOf = useKindNames();
  return [lead, namesOf(kinds), topic, children]
    .filter(Boolean)
    .join(" \u00b7 ");
}
