/** What few tests need of a test, behind one row that says what holds. */
import { type ReactNode, useState } from "react";

import {
  errorAt,
  type FieldRules,
  type Refusal,
} from "../../../api/refusal.tsx";
import { RadioGroup, TextField } from "../../../components/index.ts";
import { Details } from "../../../forms/form.tsx";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import type { Contents } from "./contents.ts";
import { type Draft, hasPassScore, type ScoreScale } from "./draft.ts";
import { InstructionsField } from "./instructions.tsx";
import { saidOfTest } from "./said.ts";
import { ScoresShownFields } from "./score.tsx";

/** The settings of the test `draft`. */
export function TestSettings({
  draft,
  items,
  contents,
  refusal,
  rules,
  onChange,
}: {
  readonly draft: Draft;
  /** The items of the test, in order, those of its question sets among them. */
  readonly items: readonly string[];
  readonly contents: Contents;
  readonly refusal: Refusal | undefined;
  readonly rules: FieldRules;
  readonly onChange: (settings: Partial<Omit<Draft, "sections">>) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const [wasOpened, setWasOpened] = useState(false);
  return (
    <Details
      label={words.testSettings}
      value={saidOfTest(draft, words, language)}
      refusal={refusal}
      onOpen={() => {
        setWasOpened(true);
      }}
    >
      <RadioGroup<Draft["navigation"]>
        label={words.navigation}
        options={[
          { value: "nonlinear", ...words.navigations.nonlinear },
          { value: "linear", ...words.navigations.linear },
        ]}
        value={draft.navigation}
        onChange={(navigation) => {
          onChange({ navigation });
        }}
      />
      <RadioGroup<ScoreScale>
        label={words.scoreScale}
        options={[
          { value: "out_of_100", ...words.scoreScales.out_of_100 },
          { value: "points", ...words.scoreScales.points },
        ]}
        value={draft.scale}
        onChange={(scale) => {
          onChange({ scale });
        }}
        {...errorAt(refusal, rules, "/score_scale")}
      />
      <ScoresShownFields
        draft={draft}
        items={items}
        contents={contents}
        refusal={refusal}
        rules={rules}
        onChange={onChange}
      />
      <TextField
        label={
          draft.scale === "out_of_100"
            ? words.passScoreOutOf100
            : words.passScore
        }
        description={words.passScoreDescription}
        name="pass_score"
        inputMode="decimal"
        autoComplete="off"
        value={draft.passScore}
        onChange={(passScore) => {
          onChange({ passScore });
        }}
        {...errorAt(refusal, rules, "/pass_score")}
      />
      {hasPassScore(draft) ? (
        <TextField
          label={words.passLabel}
          description={words.passLabelDescription}
          name="pass_label"
          autoComplete="off"
          isRequired
          value={draft.passLabel}
          onChange={(passLabel) => {
            onChange({ passLabel });
          }}
          {...errorAt(refusal, rules, "/pass_label")}
        />
      ) : null}
      <RadioGroup<Draft["explanations"]>
        label={words.explanations}
        options={[
          { value: "after_test", ...words.explanationsWhen.after_test },
          {
            value: "after_each_item",
            ...words.explanationsWhen.after_each_item,
          },
        ]}
        value={draft.explanations}
        onChange={(explanations) => {
          onChange({ explanations });
        }}
      />
      <TextField
        label={words.leastTime}
        description={words.leastTimeDescription}
        name="least_time"
        autoComplete="off"
        value={draft.leastTime}
        onChange={(leastTime) => {
          onChange({ leastTime });
        }}
        {...errorAt(refusal, rules, "/least_time_seconds")}
      />
      <InstructionsField
        value={draft.instructions}
        description={words.testInstructions}
        isRefused={
          errorAt(refusal, rules, "/instructions").errorMessage !== undefined
        }
        wasOpened={wasOpened}
        onChange={(instructions) => {
          onChange({ instructions });
        }}
      />
    </Details>
  );
}
