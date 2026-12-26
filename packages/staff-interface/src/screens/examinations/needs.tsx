/**
 * What the test of an examination needs of each candidate beside their
 * answers, as staff read and enter it: the scores that come from elsewhere,
 * and the parts that a candidate chose.
 */
import type { Entry, ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import {
  enteredDecimal,
  enteredPoints,
} from "../../language/entered-number.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";

/** What a test needs of each candidate. */
export type CandidateNeeds = NonNullable<ExaminationInFull["candidate_needs"]>;

/** A score that comes from elsewhere. */
export type NeededScore = CandidateNeeds["scores"][number];

/** A part of a test that a candidate chooses. */
export type ChosenPart = CandidateNeeds["parts"][number];

/** The least number that is written with a mark between its thousands. */
const THOUSAND = 1000;

/** What the test calls a part or a score. */
export function calledOf({
  identifier,
  title,
  label = title,
}: {
  readonly identifier: string;
  readonly title?: string;
  readonly label?: string;
}): string {
  return label ?? identifier;
}

/** How the scores of a test are written, and what each must be. */
export function useScores() {
  const { examinations: words, results } = examinationsStrings.useStrings();
  const number = new Intl.NumberFormat(useLanguage(), {
    maximumFractionDigits: 20,
    useGrouping: false,
  });
  const bound = (value: number | undefined) =>
    value === undefined ? undefined : number.format(value);
  /** How a score that may reach 1,000 is written, between the texts around. */
  const thousands = (
    before: string,
    { number_type: type, maximum = Infinity }: NeededScore,
    after = "",
  ) =>
    maximum < THOUSAND
      ? ""
      : `${before}${words.thousandsRule(type === "integer")}${after}`;
  return {
    /** A score, or nothing for a candidate without one. */
    written: (score: number | null | undefined) =>
      typeof score === "number" ? number.format(score) : "",
    /** What a field asks for. */
    ruleOf: (needed: NeededScore) => {
      const { number_type: type, minimum, maximum } = needed;
      return `${results.engine.rule(type === "integer", bound(minimum), bound(maximum))}${thousands(" ", needed, ".")}`;
    },
    /** What may stand in the column of a list. */
    listRuleOf: (needed: NeededScore) => {
      const { number_type: type, minimum, maximum } = needed;
      return `${words.list.scoreRule(type === "integer", bound(minimum), bound(maximum))}${thousands(". ", needed)}`;
    },
    /** Its name with its range. */
    withinOf: (needed: NeededScore) =>
      words.scoreWithin(
        calledOf(needed),
        bound(needed.minimum),
        bound(needed.maximum),
      ),
  };
}

/** What a test needs of each candidate, if it needs anything. */
export function EachNeeds({
  needs: { scores, parts } = { scores: [], parts: [] },
}: {
  readonly needs: CandidateNeeds | undefined;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const list = new Intl.ListFormat(useLanguage());
  const { withinOf } = useScores();
  const said = [
    ...(scores.length === 0
      ? []
      : [words.eachNeeds(list.format(scores.map(withinOf)))]),
    ...(parts.length === 0 ? [] : [words.eachChooses]),
  ];
  return said.length === 0 ? null : <p>{said.join(" ")}</p>;
}

/** The number `text` gives as the score `needed`, if it takes one so. */
export function enteredScore(
  text: string,
  { number_type: type, minimum = -Infinity, maximum = Infinity }: NeededScore,
): number | undefined {
  // Three decimals of a score that may reach 1,000 are its thousands.
  const read = maximum < THOUSAND ? enteredDecimal : enteredPoints;
  const score = read(text);
  return typeof score === "number" &&
    score >= minimum &&
    score <= maximum &&
    (type === "float" || Number.isInteger(score))
    ? score
    : undefined;
}

/**
 * The parts of `needs` chosen for `entry`: by its own context values, or else
 * by those of `examination`.
 */
export function chosenParts(
  { parts }: CandidateNeeds,
  entry: Pick<Entry, "context_values">,
  examination: ExaminationInFull,
): readonly ChosenPart[] {
  return parts.filter(({ identifier, variable }) => {
    const value =
      entry.context_values?.[variable] ??
      examination.context_values?.[variable];
    const chosen =
      value !== undefined && "list" in value
        ? value.list?.["identifier"]
        : undefined;
    return chosen?.includes(identifier) === true;
  });
}

/** The context values by which a candidate takes `chosen` of `parts` alone. */
export function choiceOf(
  { parts }: CandidateNeeds,
  chosen: readonly string[],
): NonNullable<Entry["context_values"]> {
  return Object.fromEntries(
    parts.map(({ variable }) => [
      variable,
      {
        list: {
          identifier: parts
            .filter((part) => part.variable === variable)
            .map(({ identifier }) => identifier)
            .filter((identifier) => chosen.includes(identifier)),
        },
      },
    ]),
  );
}
