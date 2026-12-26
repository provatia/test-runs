/**
 * Which scores of an assembled test candidates read, and the name of what has
 * no topic, asked for where they read the score of each topic.
 */
import type { ReactNode } from "react";

import {
  errorAt,
  type FieldRules,
  type Refusal,
} from "../../../api/refusal.tsx";
import { RadioGroup, TextField } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import type { Contents } from "../listed.ts";
import {
  type Draft,
  hasPassScore,
  type ScoresShown,
  scoresShownBy,
} from "./draft.ts";

/** The pointer of the label of the items without a topic. */
const WITHOUT_TOPIC = "/scores_shown/without_topic_label";

/** The choice of the scores that candidates of `draft` read. */
export function ScoresShownFields({
  draft,
  items,
  contents,
  refusal,
  rules,
  onChange,
}: {
  readonly draft: Draft;
  /** The items of the test, in order, once each is read. */
  readonly items: readonly string[] | undefined;
  readonly contents: Contents;
  readonly refusal: Refusal | undefined;
  readonly rules: FieldRules;
  readonly onChange: (
    settings: Partial<Pick<Draft, "scoresShown" | "withoutTopicLabel">>,
  ) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const counts = new Map<string | undefined, number>();
  let isWhole = items !== undefined;
  for (const item of items ?? []) {
    const content = contents.get(item);
    if (content === undefined) {
      isWhole = false;
    } else {
      counts.set(content.topic, (counts.get(content.topic) ?? 0) + 1);
    }
  }
  const without = counts.get(undefined) ?? 0;
  counts.delete(undefined);
  const topics = [...counts].map(([topic = "", count]) =>
    words.ofTopic(topic, count),
  );
  const said =
    topics.length === 0
      ? words.noTopics
      : [...topics, ...(without === 0 ? [] : [words.ofNoTopic(without)])]
          .join(", ")
          .concat(".");
  const refusedLabel = errorAt(refusal, rules, WITHOUT_TOPIC);
  const shown = scoresShownBy(draft);
  return (
    <>
      <RadioGroup<ScoresShown>
        label={words.scoresShown}
        options={[
          { value: "total", label: words.scoresOf.total },
          { value: "section", label: words.scoresOf.section },
          {
            value: "topic",
            label: words.scoresOf.topic,
            ...(isWhole ? { description: said } : {}),
          },
          ...(hasPassScore(draft)
            ? [{ value: "passed" as const, label: words.scoresOf.passed }]
            : []),
        ]}
        value={shown}
        onChange={(scoresShown) => onChange({ scoresShown })}
        {...errorAt(refusal, rules, "/scores_shown")}
      />
      {shown === "topic" &&
      (without > 0 || refusedLabel.errorMessage !== undefined) ? (
        <TextField
          label={words.withoutTopicLabel}
          description={words.withoutTopicDescription}
          name="without_topic_label"
          autoComplete="off"
          isRequired
          value={draft.withoutTopicLabel}
          onChange={(withoutTopicLabel) => onChange({ withoutTopicLabel })}
          {...refusedLabel}
        />
      ) : null}
    </>
  );
}
