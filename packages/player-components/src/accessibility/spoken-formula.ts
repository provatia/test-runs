/**
 * How read-aloud says a formula and a script. A voice given their text alone
 * says "102" for 10² and "1", "2" for a half, and passes over a bracket. So
 * each is taken on one line, as an option of a list shows it, whose signs are
 * then said in words. What a voice says by itself, as `+` and `=`, is its own.
 */
import {
  formulaOnOneLine,
  scriptOnOneLine,
} from "../content/formula-on-one-line.js";
import { ON_ONE_LINE, type Writing } from "../interactions/text-alternative.js";
import { localeOf } from "./languages.js";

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
}

/** The words by language. The Indonesian ones are those of MathCAT. */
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
  },
};

/** The letters of mathematics, such as 𝐯 and ℝ, of which few voices know. */
const LETTERS = /[\u2102-\u2134\u{1d400}-\u{1d7ff}]/gu;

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

/**
 * How a formula and a script are said in `language`: as they are on one line,
 * where there are no words for it.
 */
export function spokenIn(language: string | undefined): Writing {
  const words = WORDS[(language && localeOf(language)?.language) ?? ""];
  const lineOf = (formula: Element) =>
    formulaOnOneLine(formula).replaceAll(LETTERS, (letter) =>
      letter.normalize("NFKC"),
    );
  if (words === undefined) {
    return { ...ON_ONE_LINE, formula: lineOf };
  }
  return {
    formula: (formula) => {
      const line = lineOf(formula);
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
