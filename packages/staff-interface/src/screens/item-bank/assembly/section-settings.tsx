/** What few sections need of a section, behind one row that says what holds. */
import { type ReactNode, useState } from "react";

import type { Refusal } from "../../../api/refusal.tsx";
import { Checkbox, TextField } from "../../../components/index.ts";
import { Details } from "../../../forms/form.tsx";
import { sentenceCase } from "../../../language/sentence-case.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import type { Draft, DraftSection, Rules } from "./draft.ts";
import { GivenFields } from "./given.tsx";
import { InstructionsField } from "./instructions.tsx";
import { RulesFields } from "./rules.tsx";
import { saidOfSection } from "./said.ts";

/** The settings of `section`. */
export function SectionSettings({
  section,
  rules,
  index,
  isOfMany,
  isAsked,
  explanations,
  members,
  refusal,
  onChange,
}: {
  readonly section: DraftSection;
  /** The rules that hold in it. */
  readonly rules: Rules;
  /** Its place among the sections of the test, from 0. */
  readonly index: number;
  /** Whether the test has other sections. */
  readonly isOfMany: boolean;
  /** Whether what a test of one section has for itself is asked of it. */
  readonly isAsked: boolean;
  /** When candidates read the explanations of the test. */
  readonly explanations: Draft["explanations"];
  /** The members of it that the last refusal names. */
  readonly members: readonly string[];
  readonly refusal: Refusal | undefined;
  readonly onChange: (
    settings: Partial<Omit<DraftSection, "key" | "items">>,
  ) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const [wasOpened, setWasOpened] = useState(false);
  const name = String(index);
  // The time, the instructions, and the choice of a question set are its own.
  const isSet = section.questionSet !== undefined;
  return (
    <Details
      label={isOfMany ? words.sectionSettings : words.itemSettings}
      value={
        saidOfSection(
          { ...section, rules },
          index === 0,
          { explanations },
          words,
          language,
        ) || sentenceCase(words.said.isUsual, language)
      }
      refusal={refusal}
      onOpen={() => setWasOpened(true)}
    >
      {isAsked && !isSet ? (
        <TextField
          label={words.sectionTimeLimit}
          description={words.sectionTimeLimitDescription}
          name={`time-limit-${name}`}
          autoComplete="off"
          value={section.timeLimit}
          onChange={(timeLimit) => onChange({ timeLimit })}
          {...(members.includes("time_limit_seconds")
            ? { errorMessage: words.rules.timeLimit }
            : {})}
        />
      ) : null}
      {index === 0 ? null : (
        <Checkbox
          label={words.closesBefore}
          description={words.closesBeforeDescription}
          isSelected={section.closesBefore}
          onChange={(closesBefore) => onChange({ closesBefore })}
        />
      )}
      {isSet ? null : (
        <GivenFields
          section={section}
          name={name}
          rule={words.rules.select}
          members={members}
          onChange={onChange}
        />
      )}
      {isAsked ? (
        <TextField
          label={words.sectionPassScore}
          description={words.sectionPassScoreDescription}
          name={`section-pass-score-${name}`}
          inputMode="decimal"
          autoComplete="off"
          value={section.passScore}
          onChange={(passScore) => onChange({ passScore })}
          {...(members.includes("pass_score")
            ? { errorMessage: words.rules.sectionPassScore }
            : {})}
        />
      ) : null}
      <RulesFields
        rules={rules}
        explanations={explanations}
        onChange={(asked) => onChange({ rules: asked })}
      />
      {isAsked && !isSet ? (
        <InstructionsField
          value={section.instructions}
          description={words.sectionInstructions}
          isRefused={members.includes("instructions")}
          wasOpened={wasOpened}
          onChange={(instructions) => onChange({ instructions })}
        />
      ) : null}
    </Details>
  );
}
