/** What a screen says of a section of a test template, in the locale's words. */
import type { QuestionKind, TemplateSection } from "@provatia/platform-client";
import { useCallback } from "react";

import { useKindNames } from "../../../lists/kind-names.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { newTestStrings } from "../../../locales/part-strings.ts";
import { shownDuration } from "../../../time/shown.ts";
import type { Lack } from "./filled.ts";

/**
 * What tells one section from another: how many questions of which kinds it
 * has, the seconds there are for them and for each, and what a wrong answer
 * costs or each option gives.
 */
export function useFacts(): (
  section: TemplateSection,
  time: number | undefined,
) => string {
  const { template: words } = newTestStrings.useStrings();
  const namesOf = useKindNames();
  const language = useLanguage();
  return useCallback(
    (section, time) => {
      const { question_count: count, question_kinds: kinds, places } = section;
      const { least, most } = section.answer_points;
      const each = places?.[0]?.time_limit_seconds;
      return [
        words.count(count),
        namesOf(kinds),
        time === undefined ? "" : shownDuration(time, language),
        each === undefined
          ? ""
          : words.timeOfEach(shownDuration(each, language)),
        least < 0 ? words.costs(-least) : "",
        least > 0 ? words.eachGives(least, most) : "",
      ]
        .filter(Boolean)
        .join(" \u00b7 ");
    },
    [words, namesOf, language],
  );
}

/**
 * What is said of a question of the kinds it is given where `section` has none
 * of one of them, though it may stand there.
 */
export function useKindNote({
  question_kinds: own,
}: TemplateSection): (
  kinds: readonly QuestionKind[] | undefined,
) => string | undefined {
  const { section: words } = newTestStrings.useStrings();
  const namesOf = useKindNames();
  return useCallback(
    (kinds = []) =>
      kinds.every((kind) => own.includes(kind))
        ? undefined
        : words.otherKind(namesOf(own)),
    [words, namesOf, own],
  );
}

/** What `lack` is, in words. */
export function useLackWords(): (lack: Lack) => string {
  const { template: words } = newTestStrings.useStrings();
  return useCallback(({ of, count }) => words.lacks[of](count), [words]);
}
