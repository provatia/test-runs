/**
 * What a candidate may do at the items of a section: the rules an author has
 * a use for (`specs/platform/staff-interface` "Rules of a test in plain
 * words").
 */
import type { ReactNode } from "react";

import { Checkbox, Select } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import {
  type Draft,
  hasOtherRules,
  needsAnswers,
  type Rules,
  takesSingleAnswers,
  USUAL_RULES,
} from "./draft.ts";

/** How many tries are offered, 0 for as many as a candidate wants. */
const TRIES = [1, 2, 3, 4, 5, 0];

/** The rules of a section of a test that shows explanations so. */
export function RulesFields({
  rules,
  explanations,
  onChange,
}: {
  readonly rules: Rules;
  readonly explanations: Draft["explanations"];
  readonly onChange: (rules: Rules) => void;
}): ReactNode {
  const { answering: words } = itemBankStrings.useStrings().assembly;
  const { tries, may_comment: mayComment } = { ...USUAL_RULES, ...rules };
  const offered = TRIES.includes(tries)
    ? TRIES
    : [...TRIES.slice(0, -1), tries, 0];
  return (
    <>
      {takesSingleAnswers({ explanations }) ? (
        <>
          <Select<string>
            label={words.triesAtEach}
            value={String(tries)}
            options={offered.map((count) => ({
              value: String(count),
              label: words.tries(count),
            }))}
            onChange={(count) => {
              onChange({ ...rules, tries: Number(count) });
            }}
          />
          <Checkbox
            label={words.needsAnswers}
            isSelected={needsAnswers(rules)}
            onChange={(isNeeded) => {
              onChange({
                ...rules,
                may_skip: !isNeeded,
                may_be_incomplete: !isNeeded,
              });
            }}
          />
        </>
      ) : null}
      <Checkbox
        label={words.mayComment}
        isSelected={mayComment}
        onChange={(isSelected) => {
          onChange({ ...rules, may_comment: isSelected });
        }}
      />
      {hasOtherRules(rules, { explanations }) ? <p>{words.others}</p> : null}
    </>
  );
}
