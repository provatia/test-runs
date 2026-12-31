/**
 * A question of plain text, as pasted questions are read, in which a mark with
 * its number stands for each picture, and one on either side of words that
 * look otherwise.
 */
import type { Question } from "@provatia/platform-client";

import { isPoints, pointsOf } from "../answers/asked.ts";
import { titleFor } from "../answers/texts.ts";
import { RESPONSE } from "../shown.tsx";
import { wholeText } from "../words.ts";
import { MARKUP, readMarks, wordsOf, written } from "./marked.ts";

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

/** The class by which a choice shows each kind of letters, or none. */
const LABELS = {
  capital_letters: "qti-labels-upper-alpha",
  small_letters: "qti-labels-lower-alpha",
  none: "qti-labels-none",
} as const;

/** A line of the answers in plain text, with what names it. */
interface PlainLine {
  readonly id: string;
  readonly text: string;
}

/** An option in plain text. */
interface PlainOption extends PlainLine {
  /** The points it gives, if the text states those of any option. */
  readonly points?: string | undefined;
}

/** Statements in plain text, each of which belongs in one of the columns. */
export interface PlainStatements {
  readonly columns: readonly PlainLine[];
  readonly statements: readonly (PlainLine & {
    /** The `id` of its right column, as far as the text names it. */
    readonly right: string | undefined;
  })[];
}

/**
 * A question answered by choosing, among options or for each statement, or
 * without either an essay, in plain text.
 */
export interface PlainQuestion {
  /** Its text, each line of which is a paragraph. */
  readonly text: string;
  readonly options: readonly PlainOption[];
  /** The statements that it has in the place of options, if it has some. */
  readonly judged?: PlainStatements | undefined;
  /**
   * The letters before its options, which its explanation may name; none where
   * the options are the letters.
   */
  readonly labels: keyof typeof LABELS;
  /** The `id` of each right option, as far as the text names them. */
  readonly right: readonly string[];
  /** The model answer of an essay, each line a paragraph, if it has one. */
  readonly guide?: string | undefined;
  /** Why its answer is right, each line a paragraph, if the text says so. */
  readonly explanation?: string | undefined;
}

export function isEssay({ options, judged }: PlainQuestion): boolean {
  return options.length === 0 && judged === undefined;
}

/**
 * Whether `question` names a right option, or the column of each statement, or
 * is one that markers mark.
 */
export function isAnswered(question: PlainQuestion): boolean {
  const { judged, right } = question;
  return judged === undefined
    ? isEssay(question) || right.length > 0
    : judged.statements.every((statement) => statement.right !== undefined);
}

/** The lines that `question` has beneath its text, as candidates read them. */
function linesOf({ options, judged }: PlainQuestion): readonly PlainLine[] {
  return [
    ...options,
    ...(judged?.statements ?? []),
    ...(judged?.columns ?? []),
  ];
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

/**
 * The markup of `text`, in which each of `pictures` that it names stands, and
 * words between marks have their look.
 */
function markupOf(text: string, pictures: PastedPictures): string {
  return written(readMarks(escaped(text)), MARKUP).replaceAll(
    PICTURE,
    (mark, number: string) => {
      const { file, alt } = pictures[number] ?? {};
      return file === undefined
        ? mark
        : `<img src="${file}" alt="${escaped(alt ?? "").replaceAll('"', "&quot;")}"/>`;
    },
  );
}

/** The markup of `text`, each line of which is a paragraph. */
export function paragraphsOf(text: string, pictures: PastedPictures): string {
  return text
    .split("\n")
    .filter((line) => !isEmptyText(line))
    .map((line) => `<p>${markupOf(line, pictures)}</p>`)
    .join("");
}

/** The title of a question whose text says no word, if something names it. */
function titleBeside(
  question: PlainQuestion,
  pictures: PastedPictures,
): string | undefined {
  return titleFor(
    paragraphsOf(question.text, pictures),
    linesOf(question).map((line) => markupOf(line.text, pictures)),
  );
}

/**
 * The text of a question without its pictures, or where that says no word the
 * title that {@link titleFor} makes of what else is there.
 */
export function titleOf(
  question: PlainQuestion,
  pictures: PastedPictures,
): string {
  return (
    titleBeside(question, pictures) ??
    wordsOf(question.text).replaceAll(PICTURE, "").trim()
  );
}

/** The numbers of the pictures of a question, in their order. */
export function numbersOfPictures(question: PlainQuestion): readonly string[] {
  const { text, guide = "", explanation = "" } = question;
  const texts = [
    text,
    ...linesOf(question).map((line) => line.text),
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

/** The statements of a question whose right column its text names. */
function answeredIn({ judged }: PlainQuestion): PlainStatements["statements"] {
  return (judged?.statements ?? []).filter(({ right }) => right !== undefined);
}

/** What is right of the markup that {@link askedOf} gives for a question. */
export function rightIn(question: PlainQuestion): readonly string[] {
  return [
    ...question.right,
    ...answeredIn(question).map(({ id, right = "" }) => `${id} ${right}`),
  ];
}

/**
 * The markup that asks candidates `plain`. The last line of its text that says
 * something names the options, as in the item that the platform writes of it.
 * The field of an essay is left out, which would say that there is no answer,
 * and so is each statement that has none, which the page asks for beside it.
 */
export function askedOf(
  plain: PlainQuestion,
  pictures: PastedPictures,
): string {
  const { text, options, judged, labels, right } = plain;
  const answered = answeredIn(plain);
  if (options.length + answered.length === 0) {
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
  const prompt = `<qti-prompt>${asked ?? ""}</qti-prompt>`;
  if (judged !== undefined) {
    const sets = [answered, judged.columns].map((lines, index) => {
      const most = index === 0 ? 1 : answered.length;
      const choices = lines.map(
        (line) =>
          `<qti-simple-associable-choice identifier="${line.id}" match-max="${String(most)}">${markupOf(line.text, pictures)}</qti-simple-associable-choice>`,
      );
      return `<qti-simple-match-set>${choices.join("")}</qti-simple-match-set>`;
    });
    return `${before ?? ""}<qti-match-interaction class="qti-match-tabular" response-identifier="${RESPONSE}">${prompt}${sets.join("")}</qti-match-interaction>`;
  }
  const choices = options.map(
    ({ id, text: option }) =>
      `<qti-simple-choice identifier="${id}">${markupOf(option, pictures)}</qti-simple-choice>`,
  );
  return `${before ?? ""}<qti-choice-interaction class="${LABELS[labels]}" response-identifier="${RESPONSE}" max-choices="${right.length > 1 ? "0" : "1"}">${prompt}${choices.join("")}</qti-choice-interaction>`;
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
  const { text, options, judged, labels, right } = plain;
  const { guide = "", explanation = "" } = plain;
  const lineOf = (line: PlainLine) => ({
    id: line.id,
    text: markupOf(line.text, pictures),
  });
  const title = titleBeside(plain, pictures);
  return {
    language,
    ...(title !== undefined && { title }),
    text: paragraphsOf(text, pictures),
    ...(judged !== undefined
      ? {
          kind: "statements",
          columns: judged.columns.map(lineOf),
          statements: judged.statements.map((statement) => ({
            ...lineOf(statement),
            right: [statement.right ?? ""],
          })),
        }
      : isEssay(plain)
        ? {
            kind: "essay",
            ...(!isEmptyText(guide) && {
              guide: paragraphsOf(guide, pictures),
            }),
          }
        : {
            options: options.map(({ points, ...option }) => ({
              ...lineOf(option),
              ...(points !== undefined && { points: pointsOf(points) }),
            })),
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
