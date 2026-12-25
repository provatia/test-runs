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
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import type { Contents } from "./contents.ts";
import type { Draft, ScoresShown } from "./draft.ts";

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
  readonly draft: Pick<Draft, "scoresShown" | "withoutTopicLabel">;
  /** The items of the test, in order. */
  readonly items: readonly string[];
  readonly contents: Contents;
  readonly refusal: Refusal | undefined;
  readonly rules: FieldRules;
  readonly onChange: (
    settings: Partial<Pick<Draft, "scoresShown" | "withoutTopicLabel">>,
  ) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const counts = new Map<string | undefined, number>();
  for (const item of items) {
    const content = contents.get(item);
    if (content !== undefined) {
      counts.set(content.topic, (counts.get(content.topic) ?? 0) + 1);
    }
  }
  const without = counts.get(undefined) ?? 0;
  counts.delete(undefined);
  const topics = [...counts].map(([topic = "", count]) =>
    words.ofTopic(topic, count),
  );
  const refusedLabel = errorAt(refusal, rules, WITHOUT_TOPIC);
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
            description:
              topics.length === 0
                ? words.noTopics
                : [
                    ...topics,
                    ...(without === 0 ? [] : [words.ofNoTopic(without)]),
                  ]
                    .join(", ")
                    .concat("."),
          },
        ]}
        value={draft.scoresShown}
        onChange={(scoresShown) => {
          onChange({ scoresShown });
        }}
        {...errorAt(refusal, rules, "/scores_shown")}
      />
      {draft.scoresShown === "topic" &&
      (without > 0 || refusedLabel.errorMessage !== undefined) ? (
        <TextField
          label={words.withoutTopicLabel}
          description={words.withoutTopicDescription}
          name="without_topic_label"
          autoComplete="off"
          isRequired
          value={draft.withoutTopicLabel}
          onChange={(withoutTopicLabel) => {
            onChange({ withoutTopicLabel });
          }}
          {...refusedLabel}
        />
      ) : null}
    </>
  );
}
