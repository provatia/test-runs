/**
 * How read-aloud says a formula and a script. A voice given their text alone
 * says "102" for 10² and "1", "2" for a half, and passes over a bracket. So
 * each is taken on one line, as an option of a list shows it, whose signs are
 * then said in words. What a voice says by itself, as `+` and `=`, is its own.
 */
import {
  formulaOnOneLine,
  ON_ONE_LINE,
  scriptOnOneLine,
  type Writing,
} from "../content/formula-on-one-line.js";
import { localeOf } from "./languages.js";

/**
 * The alphabets of mathematics that a listener is to tell from the plain one,
 * each with its letters: a bold 𝐯 is a vector, and v its length. A letter that
 * is only slanted, or without serifs, is said as a plain one, as by MathCAT.
 */
const ALPHABETS = [
  [
    "bold",
    "\\u{1d400}-\\u{1d433}\\u{1d468}-\\u{1d49b}\\u{1d5d4}-\\u{1d607}\\u{1d63c}-\\u{1d66f}\\u{1d6a8}-\\u{1d6e1}\\u{1d71c}-\\u{1d7d7}\\u{1d7ec}-\\u{1d7f5}",
  ],
  ["script", "ℊℋℐℒℛℬℯ-ℱℳℴ\\u{1d49c}-\\u{1d4cf}"],
  ["boldScript", "\\u{1d4d0}-\\u{1d503}"],
  ["fraktur", "ℌℑℜℨℭ\\u{1d504}-\\u{1d537}"],
  ["boldFraktur", "\\u{1d56c}-\\u{1d59f}"],
  ["doubleStruck", "ℂℍℕℙℚℝℤ\\u{1d538}-\\u{1d56b}\\u{1d7d8}-\\u{1d7e1}"],
] as const;

/** What the signs of a formula, and what it gives by place alone, are called. */
interface Words {
  readonly power: string;
  readonly index: string;
  /** Before the lower and the upper limit of a sum or an integral. */
  readonly from: string;
  readonly to: string;
  /** Between a whole number and the fraction beside it. */
  readonly and: string;
  readonly signs: Readonly<Record<string, string>>;
  /** A letter of each alphabet, where `%` is the plain one. */
  readonly letters: Readonly<Record<(typeof ALPHABETS)[number][0], string>>;
}

/**
 * The words by language: the Indonesian ones, and those of the alphabets, are
 * MathCAT's, but for "tebal", which it says of a heavy sign alone.
 */
const WORDS: Readonly<Record<string, Words>> = {
  en: {
    power: "to the power of",
    index: "sub",
    from: "from",
    to: "to",
    and: "and",
    signs: {
      "/": "over",
      "√": "the square root of",
      "∛": "the cube root of",
      "∜": "the fourth root of",
      "(": "open bracket",
      ")": "close bracket",
      "[": "open square bracket",
      "]": "close square bracket",
      "|": "vertical bar",
    },
    letters: {
      bold: "bold %",
      script: "script %",
      boldScript: "bold script %",
      fraktur: "fraktur %",
      boldFraktur: "bold fraktur %",
      doubleStruck: "double struck %",
    },
  },
  id: {
    power: "pangkat",
    index: "indeks",
    from: "dari",
    to: "sampai",
    and: "",
    signs: {
      "/": "per",
      "√": "akar kuadrat dari",
      "∛": "akar pangkat tiga dari",
      "∜": "akar pangkat empat dari",
      "(": "buka kurung",
      ")": "tutup kurung",
      "[": "buka kurung siku",
      "]": "tutup kurung siku",
      "|": "garis vertikal",
    },
    letters: {
      bold: "% tebal",
      script: "aksara %",
      boldScript: "aksara % tebal",
      fraktur: "fraktur %",
      boldFraktur: "fraktur % tebal",
      doubleStruck: "struck ganda %",
    },
  },
};

/** The letters of every alphabet of mathematics, of which few voices know. */
const LETTERS = /[ℂℊ-ℓℕℙ-ℝℤℨℬℭℯ-ℱℳℴ\u{1d400}-\u{1d7ff}]+/gu;

/** The characters that Unicode has for superscripts, and for subscripts. */
const RAISED = "\\u00b2\\u00b3\\u00b9\\u2070-\\u207f";
const LOWERED = "\\u2080-\\u209c\\u1d62-\\u1d6a\\u2c7c";

const SIGN = new RegExp(`[${RAISED}]+|[${LOWERED}]+|[_^/√∛∜()[\\]|∘]`, "gu");
const IS_RAISED = new RegExp(`^[\\^${RAISED}]`, "u");
const IS_LOWERED = new RegExp(`^[_${LOWERED}]`, "u");

/** What a sum, a product, or an integral ends with before its upper limit. */
const OPERATOR = new RegExp(
  `[∑∏∫∮](?:[${LOWERED}]+|_\\([^()]*\\)|_[^(])?$`,
  "u",
);

/** What bears a script, with a subscript before a superscript or without. */
const BASE = new RegExp(
  `[\\p{L}\\p{N}′)\\]](?<![${LOWERED}])[${LOWERED}]*$`,
  "u",
);

/** An element of chemistry or a group of some, and the number of its atoms. */
const ATOMS = /(?:\p{Lu}\p{Ll}?|[)\]])\d+$/u;

/** A letter alone in brackets that bear no script, as in f(x). */
const ALONE = new RegExp(`\\((\\p{L})\\)(?![\\^${RAISED}])`, "gu");

/** How many characters before a sign are looked at for what bears it. */
const REACH = 60;

/** `line`, a formula or a script after `before`, with its signs in `words`. */
function said(line: string, before: string, words: Words): string {
  const shorter = line.replaceAll(ALONE, " $1 ");
  return shorter.replaceAll(SIGN, (sign, offset: number) => {
    const near = shorter.slice(Math.max(0, offset - REACH), offset);
    const prior = (before + near).slice(-REACH);
    const isRaised = IS_RAISED.test(sign);
    if (!isRaised && !IS_LOWERED.test(sign)) {
      // Formulas write a degree with the sign that also joins two functions.
      return sign === "∘" && /\d$/.test(prior)
        ? "°"
        : ` ${words.signs[sign] ?? sign} `;
    }
    const script = sign.normalize("NFKC").replace(/^[_^]$/, "");
    if (OPERATOR.test(prior)) {
      return ` ${isRaised ? words.to : words.from} ${script} `;
    }
    // The mass of an isotope, the charge of an ion, and the number of atoms are
    // said as they stand.
    if (
      !BASE.test(prior) ||
      (isRaised ? /^\d*[+−]$/ : ATOMS).test(isRaised ? script : prior + script)
    ) {
      return ` ${script} `;
    }
    const isOne = /^(?:[+−]?(?:\d+|\p{L}))?$/u.test(script);
    return ` ${isRaised ? words.power : words.index} ${isOne ? script : said(`(${script})`, "", words)} `;
  });
}

/** The words of `language`, where there are some. */
function wordsOf(language: string | undefined): Words | undefined {
  return WORDS[(language && localeOf(language)?.language) ?? ""];
}

/** `text` with plain letters in the place of those of mathematics. */
function inPlainLetters(text: string): string {
  return text.replaceAll(LETTERS, (letters) => letters.normalize("NFKC"));
}

/**
 * `text` with its letters of mathematics as they are said in `language`: 𝐯 as
 * "bold v", and several of one alphabet in a row as one word. Where there are
 * no words for them, they stay.
 */
export function withNamedLetters(
  text: string,
  language: string | undefined,
): string {
  const words = wordsOf(language);
  if (words === undefined) {
    return text;
  }
  const beside = "[\\p{L}\\p{N}]";
  return inPlainLetters(
    ALPHABETS.reduce<string>(
      (named, [alphabet, letters]) =>
        named.replaceAll(
          new RegExp(`(?<=(${beside})?)[${letters}]+(?=(${beside})?)`, "gu"),
          (run: string, before?: string, after?: string) =>
            (before === undefined ? "" : " ") +
            words.letters[alphabet].replace("%", inPlainLetters(run)) +
            (after === undefined ? "" : " "),
        ),
      text,
    ),
  );
}

/**
 * How a formula and a script are said in `language`: as they are on one line,
 * where there are no words for it, and with the letters that
 * {@link withNamedLetters} names, where there are.
 */
export function spokenIn(language: string | undefined): Writing {
  const words = wordsOf(language);
  if (words === undefined) {
    return {
      ...ON_ONE_LINE,
      formula: (formula) => inPlainLetters(formulaOnOneLine(formula)),
    };
  }
  return {
    formula: (formula) => {
      const line = formulaOnOneLine(formula);
      return said(
        formula.querySelector("mn + mfrac") === null
          ? line
          : line.replaceAll(/(?<=\d) (?=\d+\/\d)/g, ` ${words.and} `),
        "",
        words,
      );
    },
    script: (kind, text, before) =>
      said(scriptOnOneLine(kind, text, before), before, words),
  };
}
