/**
 * What names the answer of a question or its explanation in a text, and what
 * an answer states: the letters of the right options, or the points of each.
 */
import { isPoints } from "../../answers/asked.ts";
import { lettersOf, type PlainQuestion } from "../plain-question.ts";

/** An option's letter and its points, such as `A5`, `A=5`, or `A 5`. */
export const GIVEN = String.raw`([a-z])\s*(?:=\s*)?(\d+(?:[.,]\d+)?)(?!\d)`;

/** Nothing but such letters, each with its points. */
const ALL_GIVEN = String.raw`(?:${GIVEN}[\s,;]*)+$`;

/** The letter of an option, such as `B`, `(b)`, or `B.`. */
const LETTER = String.raw`\(?[a-z](?![\p{L}\p{N}])[.)]*`;

/**
 * An answer that only judges, such as `Benar, Salah`, or `1. True 2. False`:
 * it is of statements, or of a question that asks whether something is so.
 */
export const JUDGEMENTS =
  /^(?=.*\p{L})(?:[\s\d.,:;()/&+\u2013\u2014-]|(?<!\p{L})(?:benar|betul|bukan|dan|salah|sesuai|setuju|tepat|tidak|ya|and|correct|false|incorrect|no|right|true|wrong|yes)(?!\p{L}))+$/isu;

/** What stands between the letters of options that are right together. */
const TOGETHER = String.raw`(?:\s*[,;&+]\s*(?:(?:dan|and)\s+)?|\s+(?:dan|and)\s+)`;

/** The letters of the right options, such as `B`, or `A, C, dan D`. */
const RIGHT = `${LETTER}(?:${TOGETHER}${LETTER})*`;

/** The words that name an answer. */
const NAME = String.raw`(?:answers?|ans\.?|jawab(?:an(?:nya)?)?|key|kunci)`;

/** A word that may stand beside those, and leaves the answer the right one. */
const BESIDE = String.raw`(?:above|adalah|akhir|are|atas|benar|best|betul|choice|correct|dari|demikian|dengan|di|final|for|huruf|ialah|ini|is|jadi|letter|maka|nomor|number|of|official|option|opsi|paling|pada|pernyataan|pertanyaan|pilihan|question|resmi|right|sehingga|sesuai|so|soal|tepat|terbaik|tersebut|the|therefore|this|thus|to|untuk|yaitu|yang)`;

/** Words that name the right answer: with any other, it may be of a pupil. */
const OF_RIGHT = new RegExp(
  String.raw`^(?:(?:${NAME}|${BESIDE})(?!\p{L})[^\p{L}]*)+$`,
  "iu",
);

/** What stands between the words that name an answer and what they state. */
const STATES = String.raw`(?:\s*[:=]\s*|\s+)`;

/**
 * An answer with a colon, whatever stands behind it: a line that states no
 * letter there is of the answer too, since it must not be read to candidates
 * as the end of the last option. Behind a shorter word stands the colon, as
 * an instruction may begin with one: "Jawab soal berikut:". The end of a cell
 * is as good as a colon before a letter or a number with its full stop.
 */
const WITH_COLON = String.raw`(?:(?:answers?|jawaban(?:nya)?|kunci)(?:\s+\p{L}+){0,2}?|ans\.?|jawab|key)\s*(?:[:=]|\t(?=\s*\(?(?:[a-z]|\d{1,2})[.)]))\s*`;

/** The words before a letter that is of no option: `Kunci jawaban paket A`. */
const SERIES = String.raw`(?:bagian|class|form|kelas|kode|paket|part|room|ruang|section|seri|set|tipe|type|versi|version)\b`;

/** An answer that is stated and nothing else. */
const ALONE = String.raw`${NAME}(?:\s+(?!${SERIES})\p{L}{2,}){0,2}?${STATES}(?=${RIGHT}$|${ALL_GIVEN})`;

/** An answer in a sentence, which may go on from the letter. */
const IN_SENTENCE = String.raw`${NAME}(?:\s+\p{L}+){0,8}?\s+(?:adalah|ialah|yaitu|is|are)${STATES}(?=\(?[a-z](?:[.,;)]|$|\s+(?:dan|atau|karena|sebab|and|or|because)\b))`;

/** What names an answer before it is stated. */
export const ANSWER = new RegExp(
  String.raw`^(?:\p{L}+,?\s+){0,2}(?:${WITH_COLON}|${ALONE}|${IN_SENTENCE})`,
  "iu",
);

/** An answer named by no more than its kind, which no text of a question is. */
export const NAME_ALONE =
  /^(?:(?:contoh|kunci|model|sample)\s+){0,2}(?:answer(?:\s+key)?|ans\.?|jawab(?:an(?:nya)?)?|key|kunci)\s*[:=]/i;

/** What names an answer before its letter, whatever stands behind that. */
const BEFORE_LETTER = new RegExp(
  String.raw`^${NAME}(?:\s+(?!${SERIES})\p{L}{2,}){0,2}?\s+(?=${LETTER})`,
  "iu",
);

/** A letter that is no word: a capital, or a small one as `b.` or `(b)`. */
const OF_OPTION = /^\(?(?:[A-Z]|[a-z][.)])/;

/**
 * The answer that `words` state behind options, though not behind a colon: a
 * capital letter alone, or a letter behind the name of an answer, such as
 * `Jawaban B. Mars`.
 */
export function behindOptions(words: string): string | undefined {
  const [name = ""] = BEFORE_LETTER.exec(words) ?? [];
  const answer = words.slice(name.length);
  if (/^[A-Z]$/.test(words)) {
    return words;
  }
  return name !== "" && OF_OPTION.test(answer)
    ? OF_RIGHT.test(name)
      ? answer
      : words
    : undefined;
}

/** What heads the column of the answer in a spreadsheet. */
export const ANSWER_COLUMN = new RegExp(
  String.raw`^(?:${BESIDE}\s+){0,2}${NAME}(?:\s+(?:${NAME}|${BESIDE})){0,2}$`,
  "iu",
);

/**
 * What names an explanation before it, with what the name ends in: a colon, an
 * equals sign, a full stop, a dash, or the line. Without one the name may be
 * the first word of a sentence.
 */
export const EXPLANATION =
  /^(?:pembahasan|penjelasan|explanation)(?![\p{L}\p{N}])(?:(?:\s+(?:soal|jawaban|nomor|no\.?|for|question|answer|\d{1,3}))*\s*([:=.]|[\u2013\u2014-](?=\s)|$))?\s*/iu;

/** What stands before an explanation that does not begin its line. */
export const EXPLAINED = /\s(?=(?:Pembahasan|Penjelasan|Explanation)\s*:)/;

/** What states an answer and nothing else: the letters, or the points. */
export const STATED = new RegExp(`^(?:${RIGHT}$|${ALL_GIVEN})`, "iu");

/**
 * The letters that an answer begins with, and what it says behind them. One
 * that goes on with another letter, as `A, or C` does, leaves open which.
 */
const LETTERS_FIRST = new RegExp(
  String.raw`^(${RIGHT})(?:[.)]+\s*|[,;](?!\s*(?:(?:dan|and|atau|or)\s+)?${LETTER})\s*|\s+(?=(?:karena|sebab|because)\b)|$)(.*)$`,
  "iu",
);

/** What stands before the next letter in an answer that has words behind each. */
const NEXT_LETTERED = new RegExp(
  String.raw`(?<!\s)(?:${TOGETHER}|[.;]?\s+)(?=\(?[a-z][.)]\s)`,
  "iu",
);

/** Letters of options, such as `C`, or `C, dan D`. */
export const LETTERS = String.raw`\(?[a-z](?:[\s.,;&+/)]+(?:(?:dan|and|atau|or)\s+)?\(?[a-z](?![a-z]))*[.)]*`;

/** Such letters and nothing else. */
export const ALL_LETTERS = new RegExp(`^${LETTERS}$`, "i");

/**
 * The points that `answer` states, by the letter of their option; `undefined`
 * for a letter of which it states two.
 */
export function pointsIn(
  answer: string,
): ReadonlyMap<string, string | undefined> {
  const given = new Map<string, string | undefined>();
  if (new RegExp(`^${ALL_GIVEN}`, "i").test(answer)) {
    for (const found of answer.matchAll(new RegExp(GIVEN, "gi"))) {
      const [, letter = "", points = ""] = found;
      const id = letter.toUpperCase();
      if (isPoints(points)) {
        const isOther = given.has(id) && given.get(id) !== points;
        given.set(id, isOther ? undefined : points);
      }
    }
  }
  return given;
}

/** What goes on with the key of another question, such as `B 2. A`. */
const NEXT_KEY = /^[a-z]\s+\d{1,3}[.)]\s*[a-z](?![\p{L}\p{N}])/iu;

/** What the line of an answer says. */
interface Said {
  /** The capital letters of the right options, as `A, C`, or else the whole. */
  readonly stated: string;
  /** What it says behind those letters. */
  readonly reason: string;
}

/**
 * What `answer` says; one that leaves open which is right, or that names one
 * twice, as answers of several questions do, states no letter.
 */
export function saidIn(answer: string): Said {
  const [, right = "", reason = ""] = LETTERS_FIRST.exec(answer) ?? [];
  const letters = right.toUpperCase().match(/(?<!\p{L})\p{L}(?!\p{L})/gu) ?? [];
  return new Set(letters).size !== letters.length ||
    letters.length === 0 ||
    ALL_LETTERS.test(reason) ||
    NEXT_KEY.test(reason)
    ? { stated: answer, reason: "" }
    : { stated: letters.sort().join(", "), reason };
}

/** A letter that begins an answer, and what stands behind it. */
const LETTER_FIRST = /^\(?([a-z])(?![\p{L}\p{N}])[.)]*\s*(.*)$/isu;

/** The letter before `answer`, and those of the options it repeats behind it. */
function repeatedIn(
  answer: string,
  options: PlainQuestion["options"],
): { readonly letter: string; readonly repeated: readonly string[] } {
  const [, letter = "", behind = ""] = LETTER_FIRST.exec(answer) ?? [];
  // An option may be a sign, such as a plus.
  const textOf = (words: string) => lettersOf(words).toLowerCase() || words;
  const said = ALL_LETTERS.test(answer) ? "" : textOf(behind);
  return {
    letter: letter.toUpperCase(),
    repeated: options
      .filter(({ text }) => said !== "" && textOf(text) === said)
      .map(({ id }) => id),
  };
}

/**
 * The place of the one of `texts` that `answer` is, but for a full stop behind
 * either; -1 where that is none or several, or `answer` is the letters of some.
 */
export function placeAmong(answer: string, texts: readonly string[]): number {
  const [said, ...others] = [answer, ...texts].map((text) =>
    text.trim().replace(/\.$/, ""),
  );
  const at = others.indexOf(said ?? "");
  return STATED.test(answer) || others.lastIndexOf(said ?? "") !== at ? -1 : at;
}

/**
 * What `answer` says of `options`. It may be the words of one, or repeat those
 * of several behind their letters, as `A. Mars, C. Venus` does. Where it repeats
 * another than that of the letter, goes on otherwise behind the first, or says
 * something of each from the first on, as of the parts of a question, it leaves
 * open which are right.
 */
export function saidOf(
  answer: string,
  options: PlainQuestion["options"],
): Said {
  const texts = options.map(({ text }) => text);
  const own = options[placeAmong(answer, texts)];
  if (own !== undefined) {
    return { stated: own.id, reason: "" };
  }
  // An option may begin with initials, as `C. H. Agus Salim` does.
  const isOne = repeatedIn(answer, options).repeated.length > 0;
  const parts = (isOne ? [answer] : answer.split(NEXT_LETTERED)).map((part) =>
    repeatedIn(part, options),
  );
  if (parts.every(({ letter, repeated }) => repeated.includes(letter))) {
    const right = parts.map(({ letter }) => letter).join(", ");
    return { stated: saidIn(right).stated, reason: "" };
  }
  const [first, second] = parts;
  const isOpen =
    parts.some(({ repeated }) => repeated.length > 0) ||
    (first?.letter === "A" && second?.letter === "B");
  return isOpen ? { stated: answer, reason: "" } : saidIn(answer);
}

/** Whether `answer` states options, whatever it says behind them. */
export function isStated(answer: string): boolean {
  return STATED.test(saidIn(answer).stated);
}

/** Whether `answer` states which options are right, or judges statements. */
export function statesAnswer(answer: string): boolean {
  return isStated(answer) || JUDGEMENTS.test(answer);
}

/** Whether what the line `words` names an answer by leaves it the right one. */
export function namesRight(words: string): boolean {
  const [name = ""] = ANSWER.exec(words) ?? [];
  return name === "" || OF_RIGHT.test(name);
}

/**
 * What the line `words` states as an answer, if it is the line of one: the
 * whole line where what it names so may not be the right one, as in "Jawaban
 * siswa: B".
 */
export function answerIn(words: string): string | undefined {
  const [name] = ANSWER.exec(words) ?? [];
  if (name === undefined) {
    return undefined;
  }
  const answer = words.slice(name.length);
  return OF_RIGHT.test(name) || !statesAnswer(answer) ? answer : words;
}
