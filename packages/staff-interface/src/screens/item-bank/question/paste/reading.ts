/**
 * The questions that a text holds, written as teachers write them in a
 * document: a text with an optional number, options that begin with a letter,
 * a line with the letters of the right ones, or with each letter and its
 * points, and before or after that line an explanation; or without options and
 * with a model answer or an explanation, as an essay; or with the answers of
 * all behind them, each by the number of its question; or the rows of a
 * spreadsheet, each of the text, the options, what such a line states, and
 * the explanation. Each picture stands in it as a mark with its number.
 */
import { isPoints, MAX_OPTIONS } from "../answers/asked.ts";
import { wholeText } from "../words.ts";
import {
  isEmptyText,
  lettersOf,
  PICTURE,
  type PlainQuestion,
} from "./plain-question.ts";

/** The most blocks of a text that are read. */
export const MAX_BLOCKS = 200;

/** What a paste may leave out of a question. */
export type LeftOut = "picture" | "formula" | "table";

/**
 * What stands in a text for what was left out of it there, in each language
 * of the interface, since a text begun in one may be read in the other.
 */
const MARKS: Readonly<Record<string, LeftOut>> = {
  "[picture]": "picture",
  "[gambar]": "picture",
  "[formula]": "formula",
  "[rumus]": "formula",
  "[table]": "table",
  "[tabel]": "table",
};

/** What stands for a picture that was left out, in either language. */
const LOST_PICTURE = "[picture]";

/** What a block of a text was read as. */
export type Block =
  | {
      readonly kind: "question";
      /** The number before it, if it has one. */
      readonly number?: number | undefined;
      readonly question: PlainQuestion;
      /** What is stated as its answer, where that leaves open which is right. */
      readonly unclear?: string | undefined;
      readonly leftOut: readonly LeftOut[];
    }
  /** One that is no question, by its first words. */
  | { readonly kind: "unread"; readonly start: string };

/** What stands between two answers to one question, of which either may hold. */
export const OR = " / ";

/** The words of a block that is no question that name it. */
const START_WORDS = 8;

/** A number before a question, such as `12.` or `(12)`. */
export const NUMBERED = /^\(?(\d{1,3})[.)]\s*(?=\D|$)/;

/** A letter before an option, such as `A.`, `b)`, or `(C)`. */
export const LETTERED = /^\(?([A-Za-z])[.)](?:\s+|(?![A-Za-z][.)])|$)/;

/** An option's letter and its points, such as `A5`, `A=5`, or `A 5`. */
const GIVEN = String.raw`([a-z])\s*(?:=\s*)?(\d+(?:[.,]\d+)?)(?!\d)`;

/** Nothing but such letters, each with its points. */
const ALL_GIVEN = String.raw`(?:${GIVEN}[\s,;]*)+$`;

/** The letter of an option, such as `B`, `(b)`, or `B.`. */
const LETTER = String.raw`\(?[a-z](?![\p{L}\p{N}])[.)]*`;

/** What stands between the letters of options that are right together. */
const TOGETHER = String.raw`(?:\s*[,;&+]\s*(?:(?:dan|and)\s+)?|\s+(?:dan|and)\s+)`;

/** The letters of the right options, such as `B`, or `A, C, dan D`. */
const RIGHT = `${LETTER}(?:${TOGETHER}${LETTER})*`;

/** The words that name an answer. */
const NAME = String.raw`(?:answers?|ans\.?|jawab(?:an)?|key|kunci)`;

/** What stands between the words that name an answer and what they state. */
const STATES = String.raw`(?:\s*[:=]\s*|\s+)`;

/**
 * An answer with a colon, whatever stands behind it: a line that states no
 * letter there is of the answer too, since it must not be read to candidates
 * as the end of the last option. Behind a shorter word stands the colon, as
 * an instruction may begin with one: "Jawab soal berikut:".
 */
const WITH_COLON = String.raw`(?:(?:answers?|jawaban|kunci)(?:\s+\p{L}+){0,2}?|ans\.?|jawab|key)\s*[:=]\s*`;

/** An answer that is stated and nothing else. */
const ALONE = String.raw`${NAME}(?:\s+\p{L}+){0,2}?${STATES}(?=${RIGHT}$|${ALL_GIVEN})`;

/** An answer in a sentence, which may go on from the letter. */
const IN_SENTENCE = String.raw`${NAME}(?:\s+\p{L}+){0,8}?\s+(?:adalah|ialah|yaitu|is|are)${STATES}(?=\(?[a-z](?:[.,;)]|$|\s+(?:dan|atau|karena|sebab|and|or|because)\b))`;

/** What names an answer before it is stated. */
export const ANSWER = new RegExp(
  String.raw`^(?:\p{L}+,?\s+){0,2}(?:${WITH_COLON}|${ALONE}|${IN_SENTENCE})`,
  "iu",
);

/** An answer named by no more than its kind, which no text of a question is. */
const NAME_ALONE =
  /^(?:(?:contoh|kunci|model|sample)\s+){0,2}(?:answer(?:\s+key)?|ans\.?|jawab(?:an)?|key|kunci)\s*[:=]/i;

/** What states an answer and nothing else: the letters, or the points. */
const STATED = new RegExp(`^(?:${RIGHT}$|${ALL_GIVEN})`, "iu");

/**
 * What names an explanation before it, with what the name ends in: a colon, a
 * full stop, a dash, or the line. Without one the name may be the first word
 * of a sentence.
 */
export const EXPLANATION =
  /^(?:pembahasan|penjelasan|explanation)(?![\p{L}\p{N}])(?:(?:\s+(?:soal|jawaban|nomor|no\.?|for|question|answer|\d{1,3}))*\s*([:=.]|[\u2013\u2014-](?=\s)|$))?\s*/iu;

/** What heads the column of the answer in a spreadsheet. */
const ANSWER_COLUMN = new RegExp(
  String.raw`^(?:\p{L}+\s+){0,2}${NAME}(?:\s+\p{L}+){0,2}$`,
  "iu",
);

/**
 * The letters that an answer begins with, and what it says behind them. One
 * that goes on with another letter, as `A, or C` does, leaves open which.
 */
const LETTERS_FIRST = new RegExp(
  String.raw`^(${RIGHT})(?:[.)]+\s*|[,;](?!\s*(?:(?:dan|and|atau|or)\s+)?${LETTER})\s*|\s+(?=(?:karena|sebab|because)\b)|$)(.*)$`,
  "iu",
);

/** What stands before the next option in an answer that repeats their texts. */
const NEXT_REPEATED = new RegExp(
  String.raw`${TOGETHER}(?=\(?[a-z][.)]\s)`,
  "iu",
);

/** The number that an answer begins with, where options are counted. */
const NUMBER_FIRST = /^\(?(\d{1,3})(?:[.)]|$)/;

/** Letters of options, such as `C`, or `C, dan D`. */
const LETTERS = String.raw`\(?[a-z](?:[\s.,;&+/)]+(?:(?:dan|and|atau|or)\s+)?\(?[a-z](?![a-z]))*[.)]*`;

/** Such letters and nothing else. */
const ALL_LETTERS = new RegExp(`^${LETTERS}$`, "i");

/**
 * The number of a question and what states its answer, such as `1. A`, `1-A`,
 * or `1. A5 B4`. The number of the next is not the points of a letter.
 */
const KEY = new RegExp(
  String.raw`(?<![\p{L}\p{N}])\(?(\d{1,3})(?:\s*[.):=\u2013-])?\s*((?:${GIVEN}[\s,;]*){1,${String(MAX_OPTIONS)}}(?=\(?\d|$)|${LETTERS}(?![\p{L}\p{N}]))[\s,;|]*`,
  "giu",
);

/** What heads keys that stand together, such as `Kunci jawaban paket 2:`. */
const HEADING =
  /^(?:[\p{L}\p{N}.]+\s+){0,3}(?:answers?|jawaban|keys?|kunci)(?:\s+[\p{L}\p{N}/&-]+){0,6}\s*:?$/iu;

/** What stands between two options on one line, or before an explanation. */
export const BETWEEN =
  /(?:\t|(?<=\s)\s)(?=\(?[A-Za-z][.)])|\s(?=(?:Pembahasan|Penjelasan|Explanation)\s*:)/;

/** The asterisks that stand for bold where a line begins with it. */
const BOLD = /^(\*{1,2})(?=\S)(.+?)\1/;

/** Keys that stand together: answers, each of the question with its number. */
interface Keys {
  /** What stands before them, empty for nothing. */
  readonly heading: string;
  readonly keys: readonly {
    readonly number: number;
    readonly stated: string;
    readonly words: string;
  }[];
}

/** A line that holds something, and what its first words say it is. */
interface Line {
  readonly words: string;
  /** The keys it holds, if it holds nothing else. */
  readonly keyed?: Keys | undefined;
  /** Whether an empty line stands before it. */
  readonly followsBlank: boolean;
  /** The number it begins with. */
  readonly number?: number | undefined;
  /** The letter it begins with, as a capital. */
  readonly letter?: string | undefined;
  /** What stands after its number or its letter, or else the whole. */
  readonly rest: string;
  /** What it states as the answer, if it is the line of one. */
  readonly answer?: string | undefined;
}

/** A block as it is written. */
interface Written {
  /** The number before it, if it has one. */
  readonly number?: number | undefined;
  /** The lines of its text. */
  readonly text: readonly string[];
  readonly options: readonly string[];
  /** Whether small letters stand before its options. */
  readonly isSmall?: boolean;
  /** What each line of its answer states, or the lines of a model answer. */
  readonly answers: readonly string[];
  /** The lines of its explanation, if it has one. */
  readonly explanation?: readonly string[];
}

/** A block as it is being read. */
interface Reading extends Written {
  readonly text: string[];
  readonly options: string[];
  isSmall: boolean;
  readonly answers: string[];
  explanation?: string[];
  /** The model answer or the explanation, whichever its last lines are of. */
  ending?: string[];
  /** The last number before a line of those. */
  step?: number | undefined;
  /** Whether its text counts anew, as one that lists statements does. */
  isCounting: boolean;
}

/** The letter of the option at `index`, from 0. */
function letterOf(index: number): string {
  return String.fromCharCode(65 + index);
}

/** `text` without the marks of what was left out, which `leftOut` takes. */
function unmarked(text: string, leftOut: Set<LeftOut>): string {
  return text
    .replaceAll(/\[[a-z]+\]/gi, (found) => {
      const kind = MARKS[found.toLowerCase()];
      if (kind === undefined) {
        return found;
      }
      leftOut.add(kind);
      return "";
    })
    .replaceAll(/[^\S\n]+/g, " ")
    .trim();
}

/** The points that `answer` states, by the letter of their option. */
function pointsIn(answer: string): ReadonlyMap<string, string> {
  return new Map(
    [
      ...(new RegExp(`^${ALL_GIVEN}`, "i").test(answer)
        ? answer.matchAll(new RegExp(GIVEN, "gi"))
        : []),
    ].flatMap(([, letter = "", points = ""]) =>
      isPoints(points) ? [[letter.toUpperCase(), points]] : [],
    ),
  );
}

/** What the line of an answer says. */
interface Said {
  /** The capital letters of the right options, as `A, C`, or else the whole. */
  readonly stated: string;
  /** What it says behind those letters. */
  readonly reason: string;
}

/** The capital letters of the options that `right` names, as `A, C`. */
function lettersIn(right: string): string {
  const letters = right.toUpperCase().match(/(?<!\p{L})\p{L}(?!\p{L})/gu);
  return [...new Set(letters)].sort().join(", ");
}

/** What `answer` says; one that leaves open which is right states no letter. */
function saidIn(answer: string): Said {
  const [, right = "", reason = ""] = LETTERS_FIRST.exec(answer) ?? [];
  return right === "" || ALL_LETTERS.test(reason)
    ? { stated: answer, reason: "" }
    : { stated: lettersIn(right), reason };
}

/**
 * What `answer` says of `options`, whose texts it may repeat behind their
 * letters, as `A. Mars, C. Venus` does. Where it goes on otherwise behind the
 * first, it leaves open which are right.
 */
function saidOf(answer: string, options: PlainQuestion["options"]): Said {
  const parts = answer.split(NEXT_REPEATED).map((part) => {
    const { stated, reason } = saidIn(part);
    const option = options.find(({ id }) => id === stated);
    const isRepeated =
      option !== undefined &&
      reason !== "" &&
      lettersOf(reason) === lettersOf(option.text);
    return { stated, isRepeated };
  });
  if (parts.every(({ isRepeated }) => isRepeated)) {
    const right = parts.map(({ stated }) => stated).join(", ");
    return { stated: lettersIn(right), reason: "" };
  }
  return parts.length > 1 && parts[0]?.isRepeated === true
    ? { stated: answer, reason: "" }
    : saidIn(answer);
}

/** Whether `answer` states options, whatever it says behind them. */
function isStated(answer: string): boolean {
  return STATED.test(saidIn(answer).stated);
}

/** The block of `lines` that are no question. */
function unreadOf(lines: readonly string[]): Block {
  const words = lines.join(" ").trim().split(/\s+/);
  return { kind: "unread", start: words.slice(0, START_WORDS).join(" ") };
}

/**
 * Whether what is written so is an essay: it has no options, and a model
 * answer or an explanation. One whose answer is a letter, or the number of a
 * line in its text, has options that are not read, and one that states an
 * answer in its text is of a list of answers.
 */
function isWrittenAsEssay({
  text,
  options,
  answers,
  explanation = [],
}: Written): boolean {
  const [first = ""] = answers;
  const [, number] = NUMBER_FIRST.exec(first) ?? [];
  return (
    options.length === 0 &&
    !isEmptyText([...answers, ...explanation].join("")) &&
    !isStated(first) &&
    (number === undefined ||
      text.every((line) => NUMBERED.exec(line)?.[1] !== number)) &&
    !text
      .map((line) => line.replace(NUMBERED, ""))
      .some((line) => ANSWER.test(line) || isStated(line))
  );
}

/**
 * The block that is written so. What its answer says behind the letters is of
 * the explanation, unless it repeats the option.
 */
function blockOf(written: Written): Block {
  const { number, options, isSmall = false, answers } = written;
  const { text: lines, explanation = [] } = written;
  const guide = isWrittenAsEssay(written) ? answers : undefined;
  const leftOut = new Set<LeftOut>();
  const points = pointsIn(answers.join(", "));
  const paragraphs = (each: readonly string[]) =>
    each
      .map((line) => unmarked(line, leftOut))
      .filter((line) => line !== "")
      .join("\n");
  const text = paragraphs(lines);
  const texts = options.map((option, index) => ({
    id: letterOf(index),
    text: unmarked(option, leftOut),
    points: points.get(letterOf(index)),
  }));
  if (
    isEmptyText(text) ||
    (texts.length < 2 && guide === undefined) ||
    texts.length > MAX_OPTIONS ||
    texts.some((option) => isEmptyText(option.text))
  ) {
    return unreadOf([...lines, ...options]);
  }
  const said = (guide === undefined ? answers : [])
    .filter((answer) => !isEmptyText(answer))
    .map((answer) => saidOf(answer, texts));
  const stated = [...new Set(said.map((each) => each.stated))];
  const named = stated.length === 1 ? (stated[0] ?? "").split(", ") : [];
  const right = named.every((letter) => texts.some(({ id }) => id === letter))
    ? named
    : [];
  const guided = paragraphs(guide ?? []);
  const explained = paragraphs([
    ...said.map(({ reason }) => reason),
    ...explanation,
  ]);
  return {
    kind: "question",
    number,
    question: {
      text,
      options: texts,
      labels: isSmall ? "small_letters" : "capital_letters",
      right,
      ...(guided && { guide: guided }),
      ...(explained && { explanation: explained }),
    },
    ...(right.length === 0 &&
      points.size === 0 &&
      stated.length > 0 && { unclear: stated.join(OR) }),
    leftOut: [...leftOut],
  };
}

/** The keys that `words` hold, if they hold nothing else but a heading. */
function keyedOf(words: string): Keys | undefined {
  const bare = unmarked(words, new Set());
  const heading = bare.replaceAll(KEY, "").trim();
  const keys = [...bare.matchAll(KEY)].map(([key, number, stated = ""]) => ({
    number: Number(number),
    stated,
    words: key.trim(),
  }));
  return keys.length > 0 && (heading === "" || HEADING.test(heading))
    ? { heading, keys }
    : undefined;
}

/** The line of `words`, which stand in one, are trimmed, and are not empty. */
function lineOf(words: string, followsBlank: boolean): Line {
  const counted = NUMBERED.exec(words);
  const lettered = LETTERED.exec(words);
  const answered = ANSWER.exec(words);
  return {
    words,
    keyed: keyedOf(words),
    followsBlank,
    number: counted === null ? undefined : Number(counted[1]),
    letter: lettered?.[1]?.toUpperCase(),
    rest: words.slice((counted ?? lettered)?.[0].length ?? 0),
    answer: answered === null ? undefined : words.slice(answered[0].length),
  };
}

/** What ends a line of a text, each program having its own. */
const LINE_ENDS = /\r\n?|[\v\f\u0085\u2028\u2029]/g;

/** The lines of `text`, two options that stand on one being two. */
function linesOf(text: string): readonly Line[] {
  let followsBlank = false;
  return text
    .split("\n")
    .flatMap((line) => {
      const words = line.trim().replace(BOLD, "$2");
      return keyedOf(words) === undefined ? words.split(BETWEEN) : [words];
    })
    .flatMap((piece) => {
      const words = piece.trim();
      const read = words === "" ? [] : [lineOf(words, followsBlank)];
      followsBlank = words === "";
      return read;
    });
}

/**
 * What ends the options that stand after the line `index` of `lines` as those
 * of a question do: the line of an answer, an explanation, or neither; or
 * `undefined` where none stand there. Statements counted from 1 may stand
 * before them.
 */
function endOfOptions(
  lines: readonly Line[],
  index: number,
): "answer" | "explanation" | "neither" | undefined {
  let options = 0;
  let statements = 0;
  let end: "answer" | "explanation" | "neither" = "neither";
  let next = index + 1;
  for (let line = lines[next]; line !== undefined; line = lines[next]) {
    const { words, number, letter, answer } = line;
    next += 1;
    if (letter === letterOf(options)) {
      options += 1;
    } else if (answer === "" && options === 0) {
      // It heads the options, or what the question asks to look at.
    } else if (answer !== undefined || EXPLANATION.test(words)) {
      end = answer === undefined ? "explanation" : "answer";
      break;
    } else if (number === statements + 1 && options === 0) {
      statements += 1;
    } else if (number !== undefined || letter === letterOf(0)) {
      break;
    }
  }
  return options > 1 ? end : undefined;
}

/** The first of `lines` from the one at `index` that `isIt`, if one is. */
function nextOf(
  lines: readonly Line[],
  index: number,
  isIt: (line: Line) => boolean,
): Line | undefined {
  let next = index;
  for (let line = lines[next]; line && !isIt(line); line = lines[next]) {
    next += 1;
  }
  return lines[next];
}

/** Whether `line` names an explanation, and not as the first word of a text. */
function isExplanation({ words }: Line): boolean {
  return EXPLANATION.exec(words)?.[1] !== undefined;
}

/**
 * Whether the line `index` of `lines` gives the answer or the explanation of a
 * question whose options have not been read. What only sounds like the name of
 * an answer is of its text where they follow, such as "Jawaban yang benar:".
 */
function closes(lines: readonly Line[], index: number): boolean {
  const line = lines[index];
  return line?.answer === undefined
    ? line !== undefined && isExplanation(line)
    : NAME_ALONE.test(line.words) || endOfOptions(lines, index) === undefined;
}

/**
 * The line that shows the line `index` of `lines` to begin an essay, if it
 * does: that of a model answer or an explanation, before which stand no option
 * and no number but those of statements counted from 1.
 */
function closingAt(lines: readonly Line[], index: number): Line | undefined {
  let statements = 0;
  let next = index + 1;
  for (let line = lines[next]; line !== undefined; line = lines[next]) {
    if (closes(lines, next)) {
      return isStated(line.answer ?? "") ? undefined : line;
    }
    if (line.number === statements + 1) {
      statements += 1;
    } else if (line.number !== undefined || line.letter === letterOf(0)) {
      return undefined;
    }
    next += 1;
  }
  return undefined;
}

/** Whether `words` head the answers of the questions before them. */
function headsAnswers(words: string): boolean {
  return /^\p{Lu}/u.test(words) && HEADING.test(words);
}

/**
 * The keys that begin at `index` of `lines`, and where they end: two or more,
 * and before them their heading, which another line may follow. What stands
 * before the options of a question is of its text.
 */
function keysAt(
  lines: readonly Line[],
  index: number,
): (Keys & { readonly end: number }) | undefined {
  const [first, second] = lines.slice(index, index + 2);
  if (first === undefined) {
    return undefined;
  }
  const { words, keyed, answer = "" } = first;
  let end = index;
  if (keyed === undefined) {
    if (answer !== "" || !headsAnswers(words)) {
      return undefined;
    }
    const isOfHeading =
      second !== undefined &&
      [second.keyed, second.number, second.letter, second.answer].every(
        (each) => each === undefined,
      );
    end += isOfHeading ? 2 : 1;
  }
  const given = [];
  for (let line = lines[end]; line?.keyed; line = lines[end]) {
    given.push(line.keyed.keys);
    end += 1;
  }
  const keys = given.flat();
  if (keys.length < 2) {
    return undefined;
  }
  const next = nextOf(
    lines,
    end,
    (line) => line.number !== undefined || line.letter !== undefined,
  );
  return next?.letter === letterOf(0)
    ? undefined
    : { heading: keyed?.heading ?? words, keys, end };
}

/** The blocks of `text`, written in lines. */
function blocksOfLines(text: string): readonly Block[] {
  const lines = linesOf(text);
  const read: (Reading | Block)[] = [];
  let reading: Reading | undefined;
  /** The questions whose keys may follow, and whether some have. */
  let asked: Reading[] = [];
  let areKeyed = false;
  const end = () => {
    if (reading !== undefined) {
      read.push(reading);
      if (reading.options.length > 0) {
        asked = areKeyed ? [] : asked;
        asked.push(reading);
        areKeyed = false;
      }
    }
    reading = undefined;
  };
  /** Whether `current` follows keys as the heading of another part does. */
  const isBetween = (current: Reading | undefined): boolean =>
    areKeyed && current?.number === undefined;
  /** The number of the last question that had one. */
  let last: number | undefined;
  /**
   * Whether the line at `index` ends the explanation or the model answer of
   * `current` as another question. What stands there may itself be counted, or
   * go through the options by their letters. So a question that has a number is
   * followed by the next number, but for a step of the explanation; by another,
   * only where an answer or an explanation of its own shows it to be a question.
   * One without a number is followed by what stands after an empty line, but
   * for the line of its answer, or by the line before the next options.
   */
  const endsExplanation = (
    current: Reading,
    { number, letter, answer, followsBlank }: Line,
    index: number,
  ): boolean => {
    if (letter !== undefined) {
      return false;
    }
    const isAnswered =
      current.options.length === 0 || current.answers.length > 0;
    const begins = () => {
      const closing = isAnswered ? closingAt(lines, index) : undefined;
      if (
        closing === undefined ||
        closing.answer !== undefined ||
        current.explanation !== undefined
      ) {
        return closing !== undefined;
      }
      // The line may be the last of a list in the model answer, and the
      // explanation that of `current`: the number after it is the same then.
      const next = nextOf(
        lines,
        index + 1,
        (line) => line.number !== undefined,
      );
      return next !== undefined && next.number !== number;
    };
    const isOwn = () => {
      const closed = endOfOptions(lines, index);
      return closed === "explanation" || (closed === "answer" && isAnswered);
    };
    if (number === undefined) {
      return (
        current.number === undefined &&
        ((followsBlank &&
          answer === undefined &&
          current.ending !== undefined &&
          current.ending.length > 0) ||
          (lines[index + 1]?.letter === letterOf(0) && isOwn()))
      );
    }
    if (number === (current.number ?? NaN) + 1) {
      return (
        current.step !== current.number ||
        endOfOptions(lines, index) !== undefined ||
        begins()
      );
    }
    const isStep = number === (current.step ?? NaN) + 1;
    return isOwn() || (!isStep && begins());
  };
  /** Whether `line`, at `index`, begins another question after `current`. */
  const isNext = (current: Reading, line: Line, index: number): boolean => {
    const { words, number, followsBlank } = line;
    if (current.ending !== undefined) {
      return endsExplanation(current, line, index);
    }
    if (current.answers.length > 0) {
      return true;
    }
    if (current.options.length > 0) {
      return (
        number !== undefined ||
        (current.options.length > 1 && (followsBlank || headsAnswers(words)))
      );
    }
    // A question without options lets the next begin, but one that lists
    // numbered statements counts them from 1.
    const next = (last ?? NaN) + 1;
    return (
      number !== undefined &&
      !current.isCounting &&
      (number === next ||
        isBetween(current) ||
        (followsBlank && (current.number ?? 0) < number) ||
        closingAt(lines, index) !== undefined)
    );
  };
  /** Takes `line` as one of what `current` ends in. */
  const explain = (current: Reading, { words, number, answer }: Line): void => {
    if (current.answers.length === 0 && answer !== undefined) {
      const { stated } = saidIn(answer);
      if (STATED.test(stated)) {
        current.answers.push(stated);
        if (STATED.test(answer)) {
          return;
        }
      }
    }
    current.step = number ?? current.step;
    current.ending?.push(words);
  };
  /**
   * Takes each of `keys` as the answer of the question with its number. One
   * that is of none of them, or of two, is not matched by its place, since
   * that is of another question where one was not read.
   */
  const answerBy = ({ heading, keys }: Keys): void => {
    const left = keys.filter(({ number, stated }) => {
      const [question, ...others] = asked.filter(
        (each) => each.number === number,
      );
      if (question === undefined || others.length > 0) {
        return true;
      }
      question.answers.push(stated);
      return false;
    });
    if (left.length > 0) {
      read.push(unreadOf([heading, ...left.map(({ words }) => words)]));
    }
  };
  /** Whether an answer or an explanation at `index` would be of `current`. */
  const isOpenAt = (
    current: Reading,
    { answer }: Line,
    index: number,
  ): boolean =>
    current.options.length > 0
      ? current.explanation === undefined
      : (answer !== undefined && current.ending !== undefined) ||
        closes(lines, index);
  /** Where the lines begin that are not yet read. */
  let from = 0;
  for (const [index, line] of lines.entries()) {
    if (index < from) {
      continue;
    }
    const { words, number, letter, rest, answer } = line;
    const isOpen = reading !== undefined && isOpenAt(reading, line, index);
    const isOption =
      reading?.answers.length === 0 &&
      reading.ending === undefined &&
      letter === letterOf(reading.options.length);
    const keys =
      !isOption && (line.keyed?.heading !== "" || isOpen || isBetween(reading))
        ? keysAt(lines, index)
        : undefined;
    if (keys !== undefined) {
      end();
      areKeyed = true;
      answerBy(keys);
      from = keys.end;
      continue;
    }
    const named =
      isOpen && reading?.explanation === undefined
        ? EXPLANATION.exec(words)
        : null;
    if (
      reading !== undefined &&
      isOpen &&
      answer !== undefined &&
      (reading.options.length > 0 || reading.answers.length === 0)
    ) {
      reading.answers.push(answer);
      if (reading.options.length === 0 && !isStated(answer)) {
        reading.ending = reading.answers;
      }
    } else if (
      reading !== undefined &&
      named !== null &&
      (named[1] !== undefined ||
        (/^\p{Lu}/u.test(words) && !endsExplanation(reading, line, index)))
    ) {
      reading.ending = reading.explanation = [];
      const explained = words.slice(named[0].length);
      if (explained !== "") {
        explain(reading, lineOf(explained, false));
      }
    } else if (reading !== undefined && isOption) {
      reading.isSmall ||= /^\(?[a-z]/.test(words);
      reading.options.push(rest);
    } else if (reading === undefined || isNext(reading, line, index)) {
      end();
      reading = {
        number,
        text: [number === undefined ? words : rest],
        options: [],
        isSmall: false,
        answers: [],
        isCounting: false,
      };
      last = number ?? last;
    } else if (reading.ending !== undefined) {
      explain(reading, line);
    } else if (reading.options.length > 0) {
      reading.options.push(`${reading.options.pop() ?? ""} ${words}`);
    } else {
      reading.isCounting ||= number !== undefined;
      reading.text.push(words);
    }
  }
  end();
  return read.map((each) => ("kind" in each ? each : blockOf(each)));
}

/**
 * The rows of cells that `text` holds, as a spreadsheet copies them: a cell
 * of several lines, or with a quotation mark, stands in quotation marks.
 */
function rowsOf(text: string): readonly (readonly string[])[] {
  const rows: string[][] = [[]];
  for (const [, quoted, plain = "", after] of `${text}\n`.matchAll(
    /(?:"((?:[^"]|"")*)"(?=[\t\n])|([^\t\n]*))([\t\n])/g,
  )) {
    rows.at(-1)?.push((quoted?.replaceAll('""', '"') ?? plain).trim());
    if (after !== "\t") {
      rows.push([]);
    }
  }
  return rows.filter((row) => row.some((cell) => cell !== ""));
}

/** The block of a row of `cells`, whose first may be its number. */
function blockOfRow(cells: readonly string[], explanation: string): Block {
  const counted = /^(\d+)[.)]?$/.exec(cells[0] ?? "");
  const [asked = "", ...options] = counted === null ? cells : cells.slice(1);
  const answer = options.pop() ?? "";
  // An empty cell between two options would give those after it the letters
  // of others; the ones at the end are of rows with more options.
  const count = options.findLastIndex((cell) => cell !== "") + 1;
  if (count > 0 && answer !== "" && !STATED.test(answer)) {
    return blockOf({ text: [cells.join(" ")], options: [], answers: [] });
  }
  const named = EXPLANATION.exec(explanation);
  return blockOf({
    number: counted === null ? undefined : Number(counted[1]),
    text: asked.split("\n"),
    options: options.slice(0, count).map((cell, index) => {
      const { letter, rest } = lineOf(cell, false);
      return letter === letterOf(index) ? rest : cell;
    }),
    answers: answer.split("\n"),
    explanation: explanation
      .slice(named?.[1] === undefined ? 0 : named[0].length)
      .split("\n"),
  });
}

/** Whether `cell` names a column of explanations. */
function namesExplanation(cell: string): boolean {
  return EXPLANATION.exec(cell)?.[0] === cell && cell !== "";
}

/**
 * The blocks of `rows`, whose last column is that of the answer, but for one
 * of explanations. That one has the place its heading has, or is the last
 * where the answers then stand in more rows than they do otherwise. The
 * heading is no block.
 */
function blocksOfRows(rows: readonly (readonly string[])[]): readonly Block[] {
  const [first = [], ...others] = rows;
  const without = (row: readonly string[], column: number | undefined) =>
    column === undefined ? row : row.toSpliced(column, 1);
  const answers = (row: readonly string[], column: number | undefined) =>
    STATED.test(without(row, column).at(-1) ?? "");
  const headed = first.findIndex(namesExplanation);
  const isHeaded = headed !== -1 && !answers(first, headed);
  const body =
    isHeaded || first.some((cell) => ANSWER_COLUMN.test(cell)) ? others : rows;
  const answered = (column: number | undefined) =>
    body.filter((row) => answers(row, column)).length;
  const column = [...(isHeaded ? [headed] : []), undefined, -1].reduce(
    (best, each) => (answered(each) > answered(best) ? each : best),
  );
  const isHeading =
    answered(column) > 0 &&
    (ANSWER_COLUMN.test(without(first, column).at(-1) ?? "") ||
      (column !== undefined && namesExplanation(first.at(column) ?? "")));
  return (isHeading ? others : rows).map((row) =>
    blockOfRow(
      without(row, column),
      column === undefined ? "" : (row.at(column) ?? ""),
    ),
  );
}

/**
 * The blocks of `pasted`, in their order. A picture whose number `isHeld`
 * does not know was left out.
 */
export function blocksOf(
  pasted: string,
  isHeld: (number: string) => boolean = () => false,
): readonly Block[] {
  const text = wholeText(pasted.replaceAll(LINE_ENDS, "\n")).replaceAll(
    PICTURE,
    (mark, number: string) => (isHeld(number) ? mark : LOST_PICTURE),
  );
  const rows = rowsOf(text);
  const isSpreadsheet = rows.every(
    ([first = "", ...others]) => others.length > 2 && !LETTERED.test(first),
  );
  return rows.length > 0 && isSpreadsheet
    ? blocksOfRows(rows)
    : blocksOfLines(text);
}
