/**
 * The answers of an examination as the platform writes them, a row each, and
 * what they say of its questions: how many answered each rightly, what they
 * answered, how those who were right did in the rest of the test, and whether
 * the question or its key is to be looked at. The guide for staff states the
 * rules (`docs/staff-guide.md` "Judge the questions"); whether a key is in
 * doubt, the assessment platform says.
 */
import type { ReleaseCounts } from "@provatia/platform-client";

import { separatedRows } from "../../../spreadsheets/separated-values.ts";

/** An answer: a question that an attempt was given. */
export interface GivenAnswer {
  readonly reference: string;
  readonly name: string;
  /** The number of the attempt among those of its candidate. */
  readonly attempt: number;
  /** The number of the question, and of the last of an item of several. */
  readonly question: number;
  readonly lastQuestion?: number;
  /** The item, by which the question is one for every candidate. */
  readonly item: string;
  readonly title: string;
  readonly isOpened: boolean;
  readonly isAnnulled: boolean;
  readonly answer: string;
  readonly rightAnswer: string;
  /** Whether it is right, where anything says so. */
  readonly isRight?: boolean;
  /** Its points, unless they are awaited, and the most it gives. */
  readonly score?: number;
  readonly maximum?: number;
}

/** What may be wrong with a question. */
export type Doubt = "easy" | "hard" | "key";

/** A question as the answers show it. */
export interface JudgedQuestion {
  /** Its number, where every candidate saw it under the same. */
  readonly question?: number;
  readonly lastQuestion?: number;
  readonly title: string;
  readonly isAnnulled: boolean;
  /** Its right answer, where it is the same for everybody. */
  readonly rightAnswer: string;
  /** How many opened it. */
  readonly opened: number;
  /** Of how many of them anything says whether they were right. */
  readonly judged: number;
  /** How many were; absent where nothing says so of any. */
  readonly right?: number;
  /** The points they have on average, and the most it gives. */
  readonly score?: number;
  readonly maximum?: number;
  /**
   * The share of the points of all other questions that those who were right
   * have on average, and that of the others who opened it. A question without
   * a greatest score, or whose points are awaited, counts in none.
   */
  readonly restOfRight?: number;
  readonly restOfOthers?: number;
  /**
   * Each answer that is known to be right or wrong, and how many gave it, the
   * most frequent first.
   */
  readonly answers: readonly (readonly [string, number])[];
  readonly doubt?: Doubt;
}

/** The answers known to be right or wrong at least for a question to be hard or easy. */
const MIN_JUDGED = 30;

/** The shares of right answers beyond which a question is hard or easy. */
const HARD = 0.3;
const EASY = 0.9;

/**
 * `cell` as it was typed: the platform writes a text that a spreadsheet would
 * take for a formula, and every one that starts with `{`, as a value of QTI
 * in JSON.
 */
function typed(cell: string): string {
  if (!cell.startsWith("{")) {
    return cell;
  }
  const { base } = JSON.parse(cell) as { base: { string: string } };
  return base.string;
}

/** Each answer of `exported`, the platform's comma-separated values. */
export function* readAnswers(exported: string): Generator<GivenAnswer> {
  const rows = separatedRows(exported);
  const columns = rows.next().value?.cells ?? [];
  const places = new Map(columns.map((name, place) => [name, place]));
  for (const { cells } of rows) {
    const cell = (name: string) => cells[places.get(name) ?? -1] ?? "";
    const number = (name: string) => {
      const written = cell(name);
      return written === "" ? undefined : Number(written);
    };
    const [lastQuestion, score, maximum] = [
      number("last_question"),
      number("score"),
      number("maximum"),
    ];
    const correct = cell("correct");
    yield {
      reference: cell("reference"),
      name: cell("name"),
      attempt: Number(cell("attempt")),
      question: Number(cell("question")),
      item: cell("item"),
      title: typed(cell("title")),
      isOpened: cell("opened") === "true",
      isAnnulled: cell("annulled") === "true",
      answer: typed(cell("answer")),
      rightAnswer: typed(cell("right_answer")),
      ...(correct === "" ? {} : { isRight: correct === "true" }),
      ...(lastQuestion === undefined ? {} : { lastQuestion }),
      ...(score === undefined ? {} : { score }),
      ...(maximum === undefined ? {} : { maximum }),
    };
  }
}

class Average {
  count = 0;
  #sum = 0;

  add(share: number): void {
    this.#sum += share;
    this.count += 1;
  }

  get value(): number | undefined {
    return this.count === 0 ? undefined : this.#sum / this.count;
  }
}

/** What is counted of a question while the answers are read. */
class Tally {
  first: GivenAnswer;
  /** What is the same in every answer so far. */
  isNumbered = true;
  hasOneKey = true;
  isAnnulled = false;
  /** Whether the assessment platform has its key in doubt. */
  isKeyDoubted = false;
  opened = 0;
  judged = 0;
  right = 0;
  readonly score = new Average();
  readonly restOfRight = new Average();
  readonly restOfOthers = new Average();
  readonly answers = new Map<string, number>();

  constructor(first: GivenAnswer) {
    this.first = first;
  }

  /** Counts `given`, whose candidate has `rest` of the other points. */
  add(given: GivenAnswer, rest: number | undefined): void {
    this.isNumbered &&= given.question === this.first.question;
    this.isAnnulled ||= given.isAnnulled;
    if (!given.isOpened) {
      return;
    }
    if (this.opened === 0) {
      // One not opened names no right answer.
      this.first = given;
    }
    this.opened += 1;
    this.hasOneKey &&= given.rightAnswer === this.first.rightAnswer;
    if (given.score !== undefined) {
      this.score.add(given.score);
    }
    if (given.isRight === undefined) {
      return;
    }
    this.judged += 1;
    this.right += given.isRight ? 1 : 0;
    this.answers.set(given.answer, (this.answers.get(given.answer) ?? 0) + 1);
    if (rest !== undefined) {
      (given.isRight ? this.restOfRight : this.restOfOthers).add(rest);
    }
  }

  /** What is to be looked at, the gravest first. */
  get doubt(): Doubt | undefined {
    if (this.isAnnulled) {
      return undefined;
    }
    if (this.isKeyDoubted) {
      return "key";
    }
    if (this.judged < MIN_JUDGED) {
      return undefined;
    }
    const share = this.right / this.judged;
    return share < HARD ? "hard" : share > EASY ? "easy" : undefined;
  }

  get question(): JudgedQuestion {
    const { question, lastQuestion, title, rightAnswer, maximum } = this.first;
    const { doubt, score, restOfRight, restOfOthers } = this;
    return {
      title,
      isAnnulled: this.isAnnulled,
      rightAnswer: this.hasOneKey ? rightAnswer : "",
      opened: this.opened,
      judged: this.judged,
      answers: [...this.answers].sort(
        ([one, many], [other, more]) => more - many || (one < other ? -1 : 1),
      ),
      ...(this.isNumbered ? { question } : {}),
      ...(this.isNumbered && lastQuestion !== undefined
        ? { lastQuestion }
        : {}),
      ...(this.judged === 0 ? {} : { right: this.right }),
      ...(score.value === undefined ? {} : { score: score.value }),
      ...(maximum === undefined ? {} : { maximum }),
      ...(restOfRight.value === undefined
        ? {}
        : { restOfRight: restOfRight.value }),
      ...(restOfOthers.value === undefined
        ? {}
        : { restOfOthers: restOfOthers.value }),
      ...(doubt === undefined ? {} : { doubt }),
    };
  }
}

/** Counts `answers`, those of the first attempt of a candidate. */
function count(
  answers: readonly GivenAnswer[],
  tallies: Map<string, Tally>,
): void {
  /** The points of an answer and the most, as they count in a share. */
  const counted = ({ score, maximum }: GivenAnswer) =>
    score === undefined || maximum === undefined
      ? { score: 0, maximum: 0 }
      : { score, maximum };
  let [points, most] = [0, 0];
  for (const given of answers) {
    const { score, maximum } = counted(given);
    points += score;
    most += maximum;
  }
  for (const given of answers) {
    const { item } = given;
    const { score, maximum } = counted(given);
    const left = most - maximum;
    let tally = tallies.get(item);
    if (tally === undefined) {
      tally = new Tally(given);
      tallies.set(item, tally);
    }
    tally.add(given, left > 0 ? (points - score) / left : undefined);
  }
}

/**
 * Judges the questions of `answers`, by the first attempt of each candidate,
 * whose answers stand together, and says how many answers there are. The keys
 * in doubt are among `keysToCheck`, each by its item or, before the close for
 * whoever reads no content, by its number.
 */
export function judge(
  answers: Iterable<GivenAnswer>,
  keysToCheck: ReleaseCounts["keys_to_check"],
): {
  readonly count: number;
  readonly questions: readonly JudgedQuestion[];
} {
  const tallies = new Map<string, Tally>();
  let all = 0;
  let first: GivenAnswer[] = [];
  for (const given of answers) {
    all += 1;
    const [{ reference, attempt } = given] = first;
    if (given.reference !== reference) {
      count(first, tallies);
      first = [given];
    } else if (given.attempt === attempt) {
      first.push(given);
    }
  }
  count(first, tallies);
  for (const { key_doubted: isDoubted, number, question } of keysToCheck) {
    const tally =
      question === undefined
        ? [...tallies.values()].find(({ first }) => first.question === number)
        : tallies.get(question.item);
    if (isDoubted && tally !== undefined) {
      tally.isKeyDoubted = true;
    }
  }
  const questions = [...tallies.values()].map((tally) => tally.question);
  return {
    count: all,
    questions: questions.sort(
      (one, other) =>
        (one.question ?? Infinity) - (other.question ?? Infinity) ||
        one.title.localeCompare(other.title),
    ),
  };
}
