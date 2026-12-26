/**
 * A question of plain text, as pasted questions are read, in which a mark with
 * its number stands for each picture.
 */
import type { Question } from "@provatia/platform-client";

import { isPoints, pointsOf } from "../answers/asked.ts";
import { titleFor } from "../answers/texts.ts";
import { RESPONSE } from "../shown.tsx";
import { wholeText } from "../words.ts";

/**
 * What stands in a text for its picture of a number, such as `[picture 2]`, in
 * each language of the interface.
 */
export const PICTURE = /\[(?:picture|gambar) (\d+)\]/gi;

/** A picture that came with a text. */
export interface PastedPicture {
  /** What it shows, empty where it only decorates, `null` until it is said. */
  readonly alt: string | null;
  /** The name of its file beside the questions, once that is stored. */
  readonly file?: string;
}

/** The pictures of a text, by their numbers. */
export type PastedPictures = Readonly<
  Record<string, PastedPicture | undefined>
>;

/** The class by which a choice shows each kind of letters. */
const LABELS = {
  capital_letters: "qti-labels-upper-alpha",
  small_letters: "qti-labels-lower-alpha",
} as const;

/** An option in plain text. */
interface PlainOption {
  readonly id: string;
  readonly text: string;
  /** The points it gives, if the text states those of any option. */
  readonly points?: string | undefined;
}

/** A question answered by choosing, or without options an essay, in plain text. */
export interface PlainQuestion {
  /** Its text, each line of which is a paragraph. */
  readonly text: string;
  readonly options: readonly PlainOption[];
  /** The letters before its options, which its explanation may name. */
  readonly labels: keyof typeof LABELS;
  /** The `id` of each right option, as far as the text names them. */
  readonly right: readonly string[];
  /** The model answer of an essay, each line a paragraph, if it has one. */
  readonly guide?: string | undefined;
  /** Why its answer is right, each line a paragraph, if the text says so. */
  readonly explanation?: string | undefined;
}

/** Whether `question` is an essay. */
export function isEssay({ options }: PlainQuestion): boolean {
  return options.length === 0;
}

/** Whether `question` names a right option, or is one that markers mark. */
export function isAnswered(question: PlainQuestion): boolean {
  return isEssay(question) || question.right.length > 0;
}

/** `text` as markup shows it, in one line. */
function escaped(text: string): string {
  return wholeText(text)
    .replaceAll("\n", " ")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .trim();
}

/** Whether `text` shows nothing. */
export function isEmptyText(text: string): boolean {
  return escaped(text) === "";
}

/** The markup of `text`, in which each of `pictures` that it names stands. */
function markupOf(text: string, pictures: PastedPictures): string {
  return escaped(text).replaceAll(PICTURE, (mark, number: string) => {
    const { file, alt } = pictures[number] ?? {};
    return file === undefined
      ? mark
      : `<img src="${file}" alt="${escaped(alt ?? "").replaceAll('"', "&quot;")}"/>`;
  });
}

/** The markup of `text`, each line of which is a paragraph. */
export function paragraphsOf(text: string, pictures: PastedPictures): string {
  return text
    .split("\n")
    .filter((line) => !isEmptyText(line))
    .map((line) => `<p>${markupOf(line, pictures)}</p>`)
    .join("");
}

/** What a question says, or else what one of its pictures shows. */
export function titleOf(
  { text, options }: PlainQuestion,
  pictures: PastedPictures,
): string {
  const said = titleFor(
    paragraphsOf(text, pictures),
    options.map((option) => markupOf(option.text, pictures)),
  );
  return said ?? text.replaceAll(PICTURE, "").trim();
}

/** The numbers of the pictures of a question, in their order. */
export function numbersOfPictures({
  text,
  options,
  guide = "",
  explanation = "",
}: PlainQuestion): readonly string[] {
  const texts = [
    text,
    ...options.map((option) => option.text),
    guide,
    explanation,
  ];
  return [
    ...new Set(
      texts.flatMap((each) =>
        [...each.matchAll(PICTURE)].map(([, number = ""]) => number),
      ),
    ),
  ];
}

/** The letters and digits of `text`, which every program copies alike. */
export function lettersOf(text: string): string {
  return text.replaceAll(/[^\p{L}\p{N}]/gu, "");
}

/**
 * The markup that asks candidates `plain`. The last line of its text that says
 * something names the options, as in the item that the platform writes of it.
 * The field of an essay is left out, which would say that there is no answer.
 */
export function askedOf(
  plain: PlainQuestion,
  pictures: PastedPictures,
): string {
  const { text, options, labels, right } = plain;
  if (isEssay(plain)) {
    return paragraphsOf(text, pictures);
  }
  const lines = text.split("\n");
  const asks = Math.max(
    lines.findLastIndex(
      (line) => lettersOf(line.replaceAll(PICTURE, "")) !== "",
    ),
    0,
  );
  const [before, asked] = [lines.slice(0, asks), lines.slice(asks)].map(
    (part) => paragraphsOf(part.join("\n"), pictures),
  );
  const choices = options.map(
    ({ id, text: option }) =>
      `<qti-simple-choice identifier="${id}">${markupOf(option, pictures)}</qti-simple-choice>`,
  );
  return `${before ?? ""}<qti-choice-interaction class="${LABELS[labels]}" response-identifier="${RESPONSE}" max-choices="${right.length > 1 ? "0" : "1"}"><qti-prompt>${asked ?? ""}</qti-prompt>${choices.join("")}</qti-choice-interaction>`;
}

/** The `id` of the option that gives the most, once each states its points. */
export function bestOf(options: readonly PlainOption[]): readonly string[] {
  const given = options.map(({ points = "" }) =>
    isPoints(points) ? pointsOf(points) : NaN,
  );
  // One that is no number makes the greatest none, which stands nowhere.
  const best = options[given.indexOf(Math.max(...given))];
  return best === undefined ? [] : [best.id];
}

/** The question in `language` that `plain`, which is answered, states. */
export function questionOf(
  plain: PlainQuestion,
  pictures: PastedPictures,
  language: string,
): Question {
  const { text, options, labels, right } = plain;
  const { guide = "", explanation = "" } = plain;
  const asked = paragraphsOf(text, pictures);
  const choices = options
    .filter((option) => !isEmptyText(option.text))
    .map(({ id, text: option, points }) => ({
      id,
      text: markupOf(option, pictures),
      ...(points !== undefined && { points: pointsOf(points) }),
    }));
  const title = titleFor(
    asked,
    choices.map((choice) => choice.text),
  );
  return {
    language,
    ...(title !== undefined && { title }),
    text: asked,
    ...(isEssay(plain)
      ? {
          kind: "essay",
          ...(!isEmptyText(guide) && { guide: paragraphsOf(guide, pictures) }),
        }
      : {
          options: choices,
          look: { labels },
          ...(right.length > 1
            ? { kind: "several_answers", right }
            : { kind: "one_answer", right: right.join("") }),
        }),
    ...(!isEmptyText(explanation) && {
      explanation: paragraphsOf(explanation, pictures),
    }),
  };
}
