/**
 * What the pages before and after an attempt tell its candidate, as text:
 * what the attempt allows, when its time runs, and what follows it.
 */
import type {
  CandidateEntry,
  CandidatePenalty,
} from "@provatia/platform-client";
import { timeZoneName } from "@provatia/player-components/time-zone";

import { ATTEMPT_STRINGS } from "../../locales/attempt.ts";
import type { Language, Locale, Strings } from "../../locales/locale.ts";
import { SCORE_STRINGS } from "../../locales/score.ts";
import { rangeOf } from "../../page/outcome-value.ts";
import { platformNow } from "../platform-clock.ts";
import { type EndView, entryOf, type ViewOf } from "../views.ts";
import { shownHour, shownSoon } from "./turn.ts";

/** `seconds` in minutes, such as "112.5 minutes", as `language` writes them. */
function shownMinutes(seconds: number, language: Language): string {
  return new Intl.NumberFormat(language, {
    style: "unit",
    unit: "minute",
    unitDisplay: "long",
    maximumFractionDigits: 1,
  }).format(seconds / 60);
}

/**
 * `instant` with its date, by the day of the week where `dateStyle` is "full",
 * and its time zone.
 */
export function shownTime(
  instant: string,
  language: Language,
  dateStyle: "full" | "medium" = "medium",
): string {
  const time = new Intl.DateTimeFormat(language, {
    dateStyle,
    timeStyle: "short",
    hourCycle: "h23",
  }).format(new Date(instant));
  return `${time} ${timeZoneName(language)}`;
}

/** Whether `instant` lies ahead, by the clock of the assessment platform. */
export function isAhead(instant: string): boolean {
  return Date.parse(instant) > platformNow();
}

/** The least values of `outcomes`, such as "Score 60 of 100 and Mathematics 6 of 10". */
function shownToPass(
  outcomes: CandidateEntry["to_pass"],
  language: Language,
): string {
  const number = new Intl.NumberFormat(language);
  const words = SCORE_STRINGS[language];
  const each = outcomes.map((outcome) =>
    [
      outcome.label ?? words.score,
      number.format(outcome.pass_score ?? 0),
      rangeOf(outcome, language),
    ]
      .filter((part) => part !== undefined)
      .join(" "),
  );
  return new Intl.ListFormat(language).format(each);
}

/**
 * What a wrong answer costs, and a question left unanswered, by the `penalty`
 * of an entry: a label and its value, or none where neither takes points.
 */
function shownPenalty(
  {
    wrong_answer: wrongAnswer,
    sections,
    no_answer: noAnswer,
  }: CandidatePenalty,
  language: Language,
): readonly (readonly [string, string])[] {
  const words = ATTEMPT_STRINGS[language];
  if (wrongAnswer === "nothing") {
    return noAnswer === "nothing"
      ? []
      : [[words.unanswered, words.takePoints()]];
  }
  const where =
    sections.length === 0
      ? undefined
      : new Intl.ListFormat(language).format(sections);
  const said = [words.takePoints(where)];
  if (noAnswer !== "not_shown") {
    said.push(words.unansweredToo[noAnswer]);
  }
  return [[words.wrongAnswers, said.join(" ")]];
}

/**
 * How long an attempt of `entry` may take, a label and its value: of a test
 * that some parts leave without a limit, how long the others may; none where
 * nothing is limited.
 */
function shownTimeOf(
  { maximum_seconds: whole, limited_parts_seconds: some }: CandidateEntry,
  language: Language,
): readonly (readonly [string, string])[] {
  const words = ATTEMPT_STRINGS[language];
  if (whole !== undefined) {
    return [[words.time, shownMinutes(whole, language)]];
  }
  return some === undefined
    ? []
    : [[words.time, words.besideUnlimited(shownMinutes(some, language))]];
}

/** What the next attempt of `entry` allows, each a label and its value. */
export function allowed(
  entry: CandidateEntry,
  language: Language,
): readonly (readonly [string, string])[] {
  const words = ATTEMPT_STRINGS[language];
  const number = new Intl.NumberFormat(language);
  return [
    ...shownTimeOf(entry, language),
    ...(entry.questions === undefined
      ? []
      : [[words.questions, number.format(entry.questions)] as const]),
    ...(entry.to_pass.length === 0
      ? []
      : [[words.toPass, shownToPass(entry.to_pass, language)] as const]),
    ...(entry.penalty === undefined
      ? []
      : shownPenalty(entry.penalty, language)),
    ...entry.part_schedule.map(
      ({ title, opens_at: from, closes_at: to }, index) =>
        [
          title ?? words.part(index + 1),
          `${shownHour(from, language)} – ${shownSoon(to, language)}`,
        ] as const,
    ),
    // A pause moves the hour, which is told anew once it is over.
    ...(entry.examination_suspended
      ? []
      : [[words.startBy, shownSoon(entry.closes_at, language)] as const]),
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

/**
 * When the time of the next attempt of `entry` runs, what it counts for, and
 * whether how it is marked is not known yet.
 */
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
    ...(entry.test_described ? [] : [words.markingAwaited]),
  ];
}

/** What whoever waits to be let in with `entry` waits for. */
export function awaitedBy(entry: CandidateEntry, { waiting }: Strings): string {
  const isLimited =
    entry.maximum_seconds !== undefined ||
    entry.limited_parts_seconds !== undefined ||
    entry.ends_at !== undefined ||
    entry.part_schedule.length > 0;
  return !entry.attempt_open
    ? waiting.explanation
    : isLimited && !entry.examination_suspended
      ? `${waiting.timeGoesOn} ${waiting.resumes}`
      : waiting.resumes;
}

/** What holds for whoever waits with `entry` on a page that gets no answer. */
export function toldOffline(
  entry: CandidateEntry,
  { language, strings: { waiting } }: Locale,
): string {
  return entry.attempt_open
    ? waiting.offline()
    : isAhead(entry.closes_at)
      ? waiting.offline(shownSoon(entry.closes_at, language))
      : waiting.offlineLate;
}

/**
 * Whether the candidate cancelled a result of `entry` that they may keep after
 * all, since a rescoring has changed its scores.
 */
export function isReopened(entry: EndView["entry"]): boolean {
  return entryOf(entry)?.result_choice === "reopened";
}

/**
 * Whether the end page offers to leave Safe Exam Browser: once no result is
 * left to choose, but one that they may keep at any time, since the end of an
 * attempt leaves none of its answers to be saved
 * (`specs/platform/safe-exam-browser` "Quit link").
 */
export function mayLeave({ entry, result, choice }: ViewOf<"end">): boolean {
  const isChoiceAhead =
    (choice !== undefined && !isReopened(entry)) ||
    (result === "awaited" && entryOf(entry)?.candidates_may_cancel === true);
  return entry?.safe_exam_browser === true && !isChoiceAhead;
}

/** When the examination of `entry` closes, as long as that lies ahead. */
export function closing(
  entry: CandidateEntry | undefined,
  language: Language,
): string | undefined {
  return entry !== undefined &&
    entry.examination_state !== "closed" &&
    isAhead(entry.examination_closes_at)
    ? shownTime(entry.examination_closes_at, language, "full")
    : undefined;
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
  const closes = closing(known, language);
  const withSolutions = read === "score_responses_and_solutions";
  const made =
    known === undefined
      ? 0
      : known.attempts +
        (known.state === "completed" || known.attempt_open ? 0 : 1);
  const left =
    known === undefined ||
    known.admission_closed ||
    end === "terminated" ||
    end === "over" ||
    !isAhead(known.closes_at)
      ? 0
      : known.attempt_limit - made;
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
