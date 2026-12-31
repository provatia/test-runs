/**
 * What a question asks, as its author has it before it is saved: its texts as
 * markup, its numbers as they are typed, and the answers of every kind side by
 * side, so that a kind returned to is as it was left.
 */
import type { PlayedSound, Question } from "@provatia/platform-client";

import { enteredDecimal } from "../../../../language/entered-number.ts";
import { hasUndescribed, hasUnreadFormula, isBlank } from "../words.ts";
import { freeIdentifier } from "./identifiers.ts";
import type { Shape } from "./shapes.ts";

/** The most options, statements, and entries that the platform takes. */
export const MAX_OPTIONS = 20;

/** The most gaps in a text, or places on a picture, that the platform takes. */
export const MAX_PLACES = 50;

/** The most words to mark in a text that the platform takes. */
export const MAX_WORDS_TO_MARK = 300;

/** The most characters that the platform takes of a line that is no markup. */
const MAX_CHARACTERS = 200;

/** The kinds that a new question is offered first, in their order. */
export const PLAIN_KINDS = [
  "one_answer",
  "several_answers",
  "statements",
  "typed",
  "essay",
  "spoken",
] as const;

/** The kinds behind "More kinds", in their order. */
export const FURTHER_KINDS = [
  "pairs",
  "gaps",
  "words",
  "places",
  "labels",
  "parts",
] as const;

/** A kind behind "More kinds". */
export type FurtherKind = (typeof FURTHER_KINDS)[number];

/** A kind of question that is written here. */
export type Kind = (typeof PLAIN_KINDS)[number] | FurtherKind;

/** What each of `Asks` states but its `id`. */
type Unnamed<Asks> = Asks extends unknown ? Omit<Asks, "id"> : never;

/** What a question or a part of one, of the kind `Name`, states. */
export type Stated<Name extends Question["kind"]> = Name extends "parts"
  ? Extract<Question, { kind: Name }>
  : Unnamed<
      Extract<
        Extract<Question, { kind: "parts" }>["parts"][number],
        { kind: Name }
      >
    >;

/** An option of a question, or another line that its answers name. */
export interface DraftOption {
  /** What the question names it by, unique within it. */
  readonly id: string;
  /** Its text, a line of markup. */
  readonly text: string;
  /** What it gives where the options have points of their own. */
  readonly points?: string;
}

/** A statement of a question. */
export interface DraftStatement extends DraftOption {
  /** The `id` of its right column, if one is chosen. */
  readonly right?: string | undefined;
}

/** A column of statements, or what the entries of pairs are matched with. */
export interface DraftColumn extends DraftOption {
  /** How many of them it takes; any number when absent. */
  readonly takes?: number | undefined;
}

/** An entry to match. */
export interface DraftPair extends DraftOption {
  /** The `id` of each of its right matches. */
  readonly rights: readonly string[];
}

/** Pairs to match. */
export interface DraftPairs {
  readonly entries: readonly DraftPair[];
  /** The matches of the entries, and those that belong to none. */
  readonly matches: readonly DraftColumn[];
  /** The `id` of each match, in the order candidates find them. */
  readonly shown: readonly string[];
}

/** Words that candidates put in gaps, or on the places of a picture. */
export interface DraftBank {
  readonly words: readonly DraftColumn[];
  /** The `id` of each word, in the order candidates find them. */
  readonly shown: readonly string[];
}

/** What candidates type. */
type DraftAnswer = "number" | "text";

/** A gap of a text, with what is right in it by each way to fill it. */
export interface DraftGap {
  /** The choices of its own list. */
  readonly choices: readonly DraftOption[];
  /** The `id` of each choice, in the order candidates find them. */
  readonly shown: readonly string[];
  /** The `id` of the right one of them, if one is chosen. */
  readonly right?: string | undefined;
  /** The `id` of the right word of the bank, if one is chosen. */
  readonly word?: string | undefined;
  readonly answer: DraftAnswer;
  readonly accepted: readonly string[];
  /** The width of its field in characters, where the question states one. */
  readonly width?: number | undefined;
  /** The dashes it was saved with, and the first answer they were for. */
  readonly dashes?:
    { readonly count: number; readonly for: string } | undefined;
}

/** The gaps of a text. */
export interface DraftGaps {
  /** How candidates fill them. */
  readonly filled: "from_list" | "from_bank" | "typed";
  /** Whether a gap to type in shows a dash for each missing character. */
  readonly hasDashes: boolean;
  /**
   * What is asked in each gap, by its `id`. One that was deleted from the
   * text stays here, and is as it was where the deletion is undone.
   */
  readonly asked: Readonly<Record<string, DraftGap>>;
  readonly bank: DraftBank;
}

/** What the points of a question are given for. */
export type PointsFor = NonNullable<Stated<"several_answers">["points_for"]>;

/** How many a candidate chooses, each empty for any number. */
export interface DraftChoose {
  readonly least: string;
  readonly greatest: string;
  /** What a candidate is told who chooses fewer or more. */
  readonly text: string;
}

/** A place on a picture. */
export interface DraftPlace {
  readonly id: string;
  /** What a screen reader calls it. */
  readonly name: string;
  readonly shape: Shape;
  /** The `id` of the word that belongs on it, if one is chosen. */
  readonly word?: string | undefined;
}

/** A picture with places on it, and what is right by either way to ask. */
export interface DraftPicture {
  /** What the question calls its file, once it has one. */
  readonly file?: string;
  /** What it shows. */
  readonly description: string;
  /** Its size in pixels, in which its places are stated. */
  readonly width: number;
  readonly height: number;
  /** Whether that is the size of its file, and not of the one before it. */
  readonly isMeasured: boolean;
  readonly places: readonly DraftPlace[];
  /** The `id` of each place marked right. */
  readonly rights: readonly string[];
  /** How many places are chosen. */
  readonly choose: DraftChoose;
  /** The words that are put on the places. */
  readonly bank: DraftBank;
}

/** How answers look, each as candidates usually see it when absent. */
export interface DraftLook extends Pick<
  NonNullable<Question["look"]>,
  "labels" | "columns" | "words_side"
> {
  /** The width of a typed answer in characters, empty for the usual one. */
  readonly width: string;
  /** The height of an essay in lines, empty for the usual one. */
  readonly lines: string;
  /** The look that was read, and the kind it was read of. */
  readonly read?: {
    readonly kind: Kind;
    readonly look: NonNullable<Question["look"]>;
  };
}

/** What a part has that a question has not. */
interface PartOnly {
  readonly id: string;
}

/** What a question asks, and what its answers give. */
export interface Asked {
  readonly kind: Kind;
  /**
   * Each `id` of the stored question that it changes. Responses to that one
   * hold them and are scored again by this one, so none names anything new.
   */
  readonly spent?: readonly string[];
  /** The language of its texts, a BCP 47 tag. */
  readonly language: string;
  /** Its text, as markup of blocks. */
  readonly text: string;
  /** What stands for each sound of the text, and how it is played. */
  readonly sounds: readonly PlayedSound[];
  /**
   * The text with the gaps or the words it marked, and without, as it was
   * when a kind that marks them was left.
   */
  readonly marked?: Readonly<
    Partial<
      Record<"gap" | "word", { readonly text: string; readonly plain: string }>
    >
  >;
  /** The options of either kind that has them. */
  readonly options: readonly DraftOption[];
  /** The `id` of the one option marked right, if one is. */
  readonly right?: string | undefined;
  /** The `id` of each option marked right, where several may be. */
  readonly rights: readonly string[];
  /** Whether each option has points of its own. */
  readonly hasOptionPoints: boolean;
  readonly columns: readonly DraftColumn[];
  readonly statements: readonly DraftStatement[];
  /** What the points are given for; as the kind has it when absent. */
  readonly pointsFor?: PointsFor | undefined;
  readonly choose: DraftChoose;
  /** What the accepted answers are. */
  readonly answer: DraftAnswer;
  readonly accepted: readonly string[];
  readonly leastWords: string;
  readonly greatestWords: string;
  readonly prepareSeconds: string;
  readonly speakSeconds: string;
  /** Whether a candidate may end the preparation, and speak at once. */
  readonly beginEarly: boolean;
  /** Whether a candidate may end the recording, and hear it. */
  readonly playback: boolean;
  /** What markers read of an essay and a spoken answer, as markup. */
  readonly guide: string;
  readonly pairs: DraftPairs;
  readonly gaps: DraftGaps;
  /** The `id` of each marked word that is right. */
  readonly rightWords: readonly string[];
  readonly picture: DraftPicture;
  /** Its parts, which a part has none of. */
  readonly parts?: readonly (Asked & PartOnly)[];
  readonly look: DraftLook;
  readonly points: string;
  /** What a wrong answer takes away; empty for nothing. */
  readonly wrongCosts: string;
}

/** A part of a question. */
export type DraftPart = Asked & PartOnly;

/** What keeps a question from being whole, and where it is entered. */
export interface Fault {
  readonly kind:
    | "title"
    | "text"
    | "description"
    | "formula"
    | "long"
    | "playedTwice"
    | "playedLate"
    | "manyGaps"
    | "manyWords"
    | "transcript"
    | "captions"
    | "help"
    | "signs"
    | "options"
    | "right"
    | "marked"
    | "rights"
    | "optionPoints"
    | "best"
    | "twin"
    | "twinWord"
    | "columns"
    | "statements"
    | "statement"
    | "accepted"
    | "dashes"
    | "number"
    | "digits"
    | "words"
    | "prepare"
    | "speak"
    | "entry"
    | "pairs"
    | "match"
    | "gaps"
    | "choices"
    | "choice"
    | "bank"
    | "word"
    | "marks"
    | "rightWords"
    | "picture"
    | "pictureShows"
    | "places"
    | "placeName"
    | "rightPlace"
    | "placeWord"
    | "choose"
    | "points"
    | "wrongCosts"
    | "look"
    | "topic";
  /** The place of the field, as a {@link Place} names it. */
  readonly at: string;
  /** The number of the part that lacks it, if one does. */
  readonly part?: number;
}

/** The identifier of the element that holds the field `name`. */
export type Place = (name: string) => string;

/** The place of the field `name` of a question. */
export function placeOf(name: string): string {
  return `question-${name}`;
}

/**
 * `options` with an empty one after them, whose `id` is none of `others` and
 * is named by `named`.
 */
export function withOption<Option extends DraftOption>(
  options: readonly Option[],
  others: readonly (string | undefined)[] = [],
  named = freeIdentifier,
): readonly (Option | DraftOption)[] {
  const id = named([...options.map((option) => option.id), ...others]);
  return [...options, { id, text: "", points: "" }];
}

/** `count` empty options, whose names are none of `others`. */
export function emptyOptions(
  count: number,
  others: readonly string[] = [],
): readonly DraftOption[] {
  let options: readonly DraftOption[] = [];
  while (options.length < count) {
    options = withOption(options, others);
  }
  return options;
}

/** Those of `options` that are written. */
export function written<Option extends DraftOption>(
  options: readonly Option[],
): readonly Option[] {
  return options.filter(({ text }) => !isBlank(text));
}

/** What a candidate reads of `text`, the same of two that read the same. */
export function asRead(text: string): string {
  return text.normalize().replaceAll(/\s+/g, " ").trim();
}

/**
 * The number of the first of `lines` that reads the same as the one at
 * `index`, `undefined` where none before it does.
 */
export function twinOf(
  lines: readonly Pick<DraftOption, "text">[],
  index: number,
): number | undefined {
  const text = asRead(lines[index]?.text ?? "");
  const first = lines.findIndex((line) => asRead(line.text) === text);
  return first === index || isBlank(text) ? undefined : first + 1;
}

/** Whether `line`, which is no markup, is longer than the platform takes. */
export function isTooLong(line: string): boolean {
  return Array.from(line.trim()).length > MAX_CHARACTERS;
}

/** `option` as the API takes it. */
export function lineOf({
  id,
  text,
}: Pick<DraftOption, "id" | "text">): DraftOption {
  return { id, text };
}

/** `column` as the API takes it. */
export function columnOf({ takes, ...column }: DraftColumn): DraftColumn {
  return { ...lineOf(column), ...(takes === undefined ? {} : { takes }) };
}

/**
 * What `text`, whose field is at `at`, holds that is not whole: a picture that
 * is not described, or a formula that cannot be read.
 */
export function heldFaults(text: string, at: string): readonly Fault[] {
  return [
    ...(hasUndescribed(text) ? [{ kind: "description", at } as const] : []),
    ...(hasUnreadFormula(text) ? [{ kind: "formula", at } as const] : []),
  ];
}

/** {@link heldFaults} of each of `lines`, whose places begin with `name`. */
export function heldFaultsIn(
  lines: readonly DraftOption[],
  name: string,
  place: Place,
): readonly Fault[] {
  return lines.flatMap(({ id, text }) =>
    heldFaults(text, place(`${name}-${id}`)),
  );
}

/**
 * The faults of each of `lines`, whose places begin with `name`, and of which
 * one that reads the same as one before it is a fault of the kind `twin`.
 */
export function lineFaults(
  lines: readonly DraftOption[],
  name: string,
  place: Place,
  twin: "twin" | "twinWord" = "twin",
): readonly Fault[] {
  const twins = lines.filter((_, index) => twinOf(lines, index) !== undefined);
  return [
    ...heldFaultsIn(lines, name, place),
    ...twins.map(({ id }) => ({ kind: twin, at: place(`${name}-${id}`) })),
  ];
}

/** Whether `text` is a number of points, of at most 2 decimals. */
export function isPoints(text: string): boolean {
  const points = enteredDecimal(text);
  return (
    typeof points === "number" &&
    points >= 0 &&
    points <= 1000 &&
    /^\d+([.,]\d{1,2})?$/.test(text.trim())
  );
}

/** The number of points `text` holds. */
export function pointsOf(text: string): number {
  return enteredDecimal(text) as number;
}

/** The whole number `text` holds, `undefined` for one that is none. */
export function whole(text: string): number | undefined {
  return /^\d{1,7}$/.test(text.trim()) ? Number(text) : undefined;
}

/** Whether `text` is a whole number from `least` to `greatest`. */
export function isWithin(
  text: string,
  least: number,
  greatest: number,
): boolean {
  const number = whole(text);
  return number !== undefined && number >= least && number <= greatest;
}

/** Whether what a wrong answer to `asked` costs is asked for. */
export function mayCost({ kind, hasOptionPoints }: Asked): boolean {
  return kind === "typed" || (kind === "one_answer" && !hasOptionPoints);
}

/** The member of what a wrong answer to `asked` costs, if it costs any. */
export function costOf(asked: Asked): object {
  const costs = pointsOf(asked.wrongCosts.trim() || "0");
  return mayCost(asked) && costs > 0 ? { wrong_costs: costs } : {};
}

/** Whether a wrong answer to `asked` takes away what a right one gives. */
export function takesAway({ kind }: Asked): boolean {
  return kind === "several_answers" || kind === "words" || kind === "places";
}

/** What the points of `asked`, of whatever kind it has become, are given for. */
export function pointsForIn(asked: Asked): PointsFor {
  const { kind, pointsFor } = asked;
  return pointsFor === undefined
    ? kind === "gaps" || kind === "parts"
      ? "each"
      : "all"
    : pointsFor === "each_right" && !takesAway(asked)
      ? "each"
      : pointsFor;
}

/** Whether the points of `asked` are given for each right answer. */
export function isForEach(asked: Asked): boolean {
  return pointsForIn(asked) !== "all";
}

/** Whether `asked` has points as a whole. */
export function hasPoints(asked: Asked): boolean {
  return asked.kind === "parts"
    ? !isForEach(asked)
    : asked.kind !== "one_answer" || !asked.hasOptionPoints;
}

/** The member that says what the points of `asked` are given for. */
export function pointsForOf(asked: Asked): object {
  return isForEach(asked) ? { points_for: pointsForIn(asked) } : {};
}

/**
 * `shown`, the order in which candidates find what an author writes, with `id`
 * at a place drawn by chance: any place that follows from the order of writing
 * tells what is right to whoever knows the editor.
 */
export function withDrawn(
  shown: readonly string[],
  id: string,
): readonly string[] {
  const [drawn = 0] = crypto.getRandomValues(new Uint32Array(1));
  return shown.toSpliced(drawn % (shown.length + 1), 0, id);
}

/**
 * `lines`, of which `rights` are right, each once a place, with the times that
 * each may be taken: as often as it is right, and where all were given as
 * many, as often as any is, since one that may be taken more often than the
 * others is seen to be right twice.
 */
export function withTimes(
  lines: readonly DraftColumn[],
  rights: readonly (string | undefined)[],
): readonly DraftColumn[] {
  const timesOf = (id: string) => rights.filter((right) => right === id).length;
  const isAlike = new Set(lines.map(({ takes }) => takes)).size === 1;
  const most = Math.max(...lines.map(({ id }) => timesOf(id)));
  return lines.map((line) =>
    line.takes === undefined
      ? line
      : {
          ...line,
          takes: Math.max(line.takes, isAlike ? most : timesOf(line.id)),
        },
  );
}

/** Those of `lines` that are written, in the order `shown`. */
export function inOrder<Line extends DraftOption>(
  lines: readonly Line[],
  shown: readonly string[],
): readonly Line[] {
  const all = written(lines);
  return shown.flatMap((id) => all.find((line) => line.id === id) ?? []);
}
