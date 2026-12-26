/**
 * What the pages before and after an attempt tell its candidate, as text:
 * what the attempt allows, when its time runs, and what follows it.
 */
import type { CandidateEntry } from "@provatia/platform-client";

import { ATTEMPT_STRINGS } from "../../locales/attempt.ts";
import type { Language } from "../../locales/locale.ts";
import { shownSoon } from "../pages.ts";
import { entryOf, type ViewOf } from "../views.ts";

/** `seconds` in minutes, such as "112.5 minutes", as `language` writes them. */
function shownMinutes(seconds: number, language: Language): string {
  return new Intl.NumberFormat(language, {
    style: "unit",
    unit: "minute",
    unitDisplay: "long",
    maximumFractionDigits: 1,
  }).format(seconds / 60);
}

/** `instant` with the day of the week, as `language` writes it. */
function shownDay(instant: string, language: Language): string {
  return new Intl.DateTimeFormat(language, {
    dateStyle: "full",
    timeStyle: "short",
    hourCycle: "h23",
  }).format(new Date(instant));
}

/** What the next attempt of `entry` allows, each a label and its value. */
export function allowed(
  entry: CandidateEntry,
  language: Language,
): readonly (readonly [string, string])[] {
  const words = ATTEMPT_STRINGS[language];
  const number = new Intl.NumberFormat(language);
  return [
    ...(entry.maximum_seconds === undefined
      ? []
      : [[words.time, shownMinutes(entry.maximum_seconds, language)] as const]),
    ...(entry.questions === undefined
      ? []
      : [[words.questions, number.format(entry.questions)] as const]),
    ...entry.part_schedule.map(
      ({ test_part: part, title = part, opens_at: from, closes_at: to }) =>
        [
          title,
          `${shownSoon(from, language)} – ${shownSoon(to, language)}`,
        ] as const,
    ),
    [words.startBy, shownSoon(entry.closes_at, language)],
    ...(entry.attempt_limit === 1
      ? []
      : [
          [
            words.attempt,
            words.attemptOf(entry.attempts + 1, entry.attempt_limit),
          ] as const,
        ]),
  ];
}

/** When the time of the next attempt of `entry` runs, and what it counts for. */
export function aboutTime(
  entry: CandidateEntry,
  language: Language,
): readonly string[] {
  const words = ATTEMPT_STRINGS[language];
  const { ends_at: end, ranked_attempt: ranked } = entry;
  return [
    entry.part_schedule.length > 0
      ? words.byTheClock
      : entry.maximum_seconds === undefined
        ? words.begins
        : words.fromStart,
    ...(end === undefined
      ? []
      : [words.everyoneStops(shownSoon(end, language))]),
    ...(ranked === undefined || entry.attempt_limit === 1
      ? []
      : [words.ranked[ranked]]),
  ];
}

/**
 * Whether the end page offers to leave Safe Exam Browser: once no result is
 * left to choose, since the end of an attempt leaves none of its answers to
 * be saved (`specs/platform/safe-exam-browser` "Quit link").
 */
export function mayLeave({ entry, result, choice }: ViewOf<"end">): boolean {
  const isChoiceAhead =
    choice !== undefined ||
    (result === "awaited" && entryOf(entry)?.candidates_may_cancel === true);
  return entry?.safe_exam_browser === true && !isChoiceAhead;
}

/**
 * What follows the attempt of `view`, beside its result: when and where the
 * candidate reads what is not there yet, and whether another attempt is left.
 */
export function whatFollows(
  { end, entry, result, chosen }: ViewOf<"end">,
  language: Language,
): readonly string[] {
  const words = ATTEMPT_STRINGS[language];
  const read = entry?.candidates_read;
  const known = entryOf(entry);
  const isAhead = (instant: string) => Date.parse(instant) > Date.now();
  const closes =
    known !== undefined && isAhead(known.examination_closes_at)
      ? shownDay(known.examination_closes_at, language)
      : undefined;
  const withSolutions = read === "score_responses_and_solutions";
  const made =
    known === undefined
      ? 0
      : known.attempts +
        (known.state === "completed" || known.attempt_open ? 0 : 1);
  const left =
    known === undefined || end === "terminated" || end === "over"
      ? 0
      : isAhead(known.closes_at)
        ? known.attempt_limit - made
        : 0;
  return [
    ...(chosen === "cancelled"
      ? []
      : read === "nothing"
        ? [words.toldLater]
        : result === undefined
          ? [words.readLater(withSolutions, closes)]
          : withSolutions &&
              known?.solutions_shown === "at_close" &&
              closes !== undefined
            ? [words.solutionsLater(closes)]
            : []),
    ...(known === undefined || left < 1
      ? []
      : [words.attemptsLeft(left, shownSoon(known.closes_at, language))]),
    ...(result === undefined ? [words.mayClose] : []),
  ];
}
