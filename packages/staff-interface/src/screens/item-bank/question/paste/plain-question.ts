/** A question of plain text, as pasted questions are read. */
import type { Question } from "@provatia/platform-client";

import { isPoints, pointsOf } from "../answers/asked.ts";

/** An option in plain text. */
interface PlainOption {
  readonly id: string;
  readonly text: string;
  /** The points it gives, if the text states those of any option. */
  readonly points?: string | undefined;
}

/** A question of one right answer in plain text. */
export interface PlainQuestion {
  /** Its text, each line of which is a paragraph. */
  readonly text: string;
  readonly options: readonly PlainOption[];
  /** The `id` of the right option, if the text names one. */
  readonly right?: string | undefined;
  /** Why that one is right, each line a paragraph, if the text says so. */
  readonly explanation?: string | undefined;
}

/** `text` as markup shows it, without the control characters XML has none of. */
function escaped(text: string): string {
  return text
    .replaceAll(/[^\P{Cc}\t]/gu, "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .trim();
}

/** Whether `text` shows nothing. */
export function isBlank(text: string): boolean {
  return escaped(text) === "";
}

/** The markup of `text`, each line of which is a paragraph. */
function paragraphsOf(text: string): string {
  return text
    .split("\n")
    .filter((line) => !isBlank(line))
    .map((line) => `<p>${escaped(line)}</p>`)
    .join("");
}

/** The `id` of the option that gives the most, once each states its points. */
export function bestOf(options: readonly PlainOption[]): string | undefined {
  const given = options.map(({ points = "" }) =>
    isPoints(points) ? pointsOf(points) : NaN,
  );
  // One that is no number makes the greatest none, which stands nowhere.
  return options[given.indexOf(Math.max(...given))]?.id;
}

/** The question in `language` that `plain` states, whose right option is `right`. */
export function questionOf(
  { text, options, explanation = "" }: PlainQuestion,
  right: string,
  language: string,
): Question {
  return {
    kind: "one_answer",
    language,
    text: paragraphsOf(text),
    options: options
      .filter((option) => !isBlank(option.text))
      .map(({ id, text: option, points }) => ({
        id,
        text: escaped(option),
        ...(points !== undefined && { points: pointsOf(points) }),
      })),
    right,
    ...(!isBlank(explanation) && { explanation: paragraphsOf(explanation) }),
  };
}
