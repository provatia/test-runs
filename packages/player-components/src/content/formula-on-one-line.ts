/**
 * A formula of MathML as people write it on one line, such as `1/2`, `x²`, or
 * `√(a+b)`, and a script of HTML, where only text can stand for them. The
 * assessment platform writes them so as well, in the title it makes of a
 * question, by which the staff interface knows that title again:
 * `crates/provatia-authoring/tests/formulas.json` holds both to one form.
 */
import { fenced } from "./fences.js";
import { lettersOf } from "./math-letters.js";

/** The elements that only hold others side by side. */
const ROWS = "mrow, mstyle, mpadded";

/** The sign of a root by its index, where it has one of its own. */
const ROOTS: Readonly<Record<string, string>> = { 3: "∛", 4: "∜" };

/** The elements that write one thing above or below another. */
const SCRIPTS = [
  "msub",
  "msup",
  "msubsup",
  "munder",
  "mover",
  "munderover",
  "mmultiscripts",
];

/**
 * How each kind of script is written: `as` holds the characters that Unicode
 * names superscripts or subscripts, each in the place that what it stands for
 * has in `of`, and `sign` goes before a script that they cannot write. The
 * other letters that Unicode raises are those of phonetic alphabets.
 */
const WRITTEN = {
  sup: { sign: "^", of: "0123456789+−=()in", as: "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁱⁿ" },
  sub: {
    sign: "_",
    of: "0123456789+−=()aehijklmnoprstuvxβγρφχ",
    as: "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵦᵧᵨᵩᵪ",
  },
};

/**
 * The raised end of an ordinal, as of 1st, nth, or 2e, or of an abbreviation,
 * as of Mlle or no, after the character before it, or the half of one that a
 * letter of mathematics, such as 𝑛, ends with.
 */
const RAISED_END =
  /^(?:[\p{Alphabetic}\p{N}\p{Surrogate}](?:st|nd|rd|th)|\d(?:er|re|e|o)|[Nn]o|\p{Uppercase}\p{Lowercase}{2,})$/u;

/** A kind of script, by the name of its element in HTML. */
export type ScriptKind = keyof typeof WRITTEN;

/** How text gives a formula, and a script of the kind `kind` after `before`. */
export interface Writing {
  readonly formula: (formula: Element) => string;
  readonly script: (kind: ScriptKind, text: string, before: string) => string;
}

/** A part of a formula. */
interface Part {
  /** The name of its element. */
  readonly kind: string;
  /** It on one line. */
  readonly line: string;
}

/**
 * `parts`, which stand side by side, on one line. What would read as one is
 * apart: two numbers, a fraction or a root and a letter, and a script and a
 * letter that follows its own.
 */
function sideBySide(parts: readonly Part[]): string {
  let line = "";
  let before = "";
  let last = "";
  for (const { kind, line: next } of parts) {
    const characters = Array.from(next);
    const [after = ""] = characters;
    const areBoth = (what: RegExp) => what.test(before) && what.test(after);
    const areApart =
      areBoth(/\p{N}/u) ||
      ([last, kind].includes("mfrac") || ["msqrt", "mroot"].includes(last)
        ? areBoth(/[\p{Alphabetic}\p{N}]/u)
        : SCRIPTS.includes(last) && areBoth(/\p{Alphabetic}/u));
    line += areApart ? ` ${next}` : next;
    before = characters.at(-1) ?? before;
    last = kind;
  }
  return line;
}

/** `line` in brackets, unless it is one character, or stands in some. */
function inBrackets(line: string): string {
  const characters = Array.from(line);
  let open = 0;
  const isOne = characters.every((character, index) => {
    open += character === "(" ? 1 : character === ")" ? -1 : 0;
    return open > 0 || index === characters.length - 1;
  });
  return isOne ? line : `(${line})`;
}

/**
 * `parts` on one line, in brackets where nothing else holds them together: more
 * than one, a fraction, words, and, where they `bear` a script or a root, a
 * script, whose own would read as one with the next.
 */
function asOne(parts: readonly Part[], bear = false): string {
  const line = sideBySide(parts);
  const [{ kind } = { kind: "" }] = parts;
  const isOne =
    parts.length < 2 &&
    kind !== "mfrac" &&
    !(bear && SCRIPTS.includes(kind)) &&
    !/\s/.test(line.trim());
  return isOne ? line : inBrackets(line);
}

/** `elements`, with what the rows among them hold in their place. */
function flat(elements: readonly Element[]): readonly Element[] {
  return elements.flatMap((element) =>
    element.matches(ROWS) ? flat([...element.children]) : [element],
  );
}

/**
 * `text`, a script of the kind `kind`, after `before`: in the characters that
 * Unicode has for scripts where they write all of it, and otherwise after a
 * sign, in brackets where it is more than one character. The end of an ordinal
 * or an abbreviation keeps its letters, and a mark that is no letter, number, or
 * infinity, such as that of a degree, stands alone.
 */
export function scriptOnOneLine(
  kind: ScriptKind,
  text: string,
  before: string,
): string {
  const { sign, of, as } = WRITTEN[kind];
  const script = text.trim();
  const last = before.at(-1);
  if (kind === "sup" && last !== undefined && RAISED_END.test(last + script)) {
    return script;
  }
  const written = Array.from(
    script,
    (character) => as[of.indexOf(character.replace(/[-–]/, "−"))],
  );
  if (!written.includes(undefined)) {
    return written.join("");
  }
  if (!/[\p{Alphabetic}\p{N}∞]/u.test(script)) {
    return script;
  }
  return sign + inBrackets(script);
}

/**
 * `formula`, a `math` element or a part of one, on one line, its letters in the
 * alphabet that a `mathvariant` gives them.
 */
export function formulaOnOneLine(formula: Element): string {
  const held = [...formula.children];
  const partsOf = (elements: readonly Element[]) =>
    flat(elements).map((element) => ({
      kind: element.localName,
      line: formulaOnOneLine(element),
    }));
  const one = (index: number, bears = false) =>
    asOne(partsOf(held.slice(index, index + 1)), bears);
  /** `scripts` after `base`, in turn of the `kinds`. */
  const written = (
    scripts: readonly Element[],
    kinds: readonly ScriptKind[],
    base = "",
  ) =>
    scripts
      .map((script, index) => {
        const line = formulaOnOneLine(script);
        // The accent over a letter is no script, and an ordinal is written in
        // words.
        return script.matches("munder > mo, mover > mo, munderover > mo")
          ? line
          : scriptOnOneLine(
              kinds[index % kinds.length] ?? "sup",
              line,
              script.localName === "mtext" ? base : "",
            );
      })
      .join("");
  const withScripts = (...kinds: readonly ScriptKind[]) => {
    const base = one(0, true);
    return base + written(held.slice(1), kinds, base);
  };
  switch (formula.localName) {
    // What annotates a formula, and what only leaves its own room free.
    case "annotation":
    case "annotation-xml":
    case "mphantom":
      return "";
    case "mspace":
      return formula.getAttribute("linebreak") === "newline" ? "; " : " ";
    case "mtable":
    case "mstack":
    case "msgroup":
    case "mlongdiv":
      return held
        .filter(({ localName }) => localName !== "msline")
        .map(formulaOnOneLine)
        .join("; ");
    case "mtr":
    case "mlabeledtr":
      return held.map(formulaOnOneLine).join(" ");
    case "mfenced":
      return fenced(formula, held.map(formulaOnOneLine), String).join("");
    case "msqrt":
      return `√${asOne(partsOf(held), true)}`;
    case "mroot": {
      const [root, index] = [one(0, true), one(1)];
      const sign = ROOTS[index];
      return sign === undefined ? `${root}^(1/${index})` : sign + root;
    }
    case "mfrac":
      // Without its line, two rows, as those of a binomial coefficient.
      return Number.parseFloat(formula.getAttribute("linethickness") ?? "") ===
        0
        ? held.map(formulaOnOneLine).join("; ")
        : `${one(0)}/${one(1)}`;
    case "msub":
    case "munder":
      return withScripts("sub");
    case "msup":
    case "mover":
      return withScripts("sup");
    case "msubsup":
    case "munderover":
      return withScripts("sub", "sup");
    case "mmultiscripts": {
      // Those of its second half stand before the base, as the numbers of an
      // isotope.
      const half = held.findIndex(
        ({ localName }) => localName === "mprescripts",
      );
      const before = half === -1 ? [] : held.slice(half + 1);
      const after = held.slice(1, half === -1 ? undefined : half);
      return (
        written(before, ["sub", "sup"]) +
        one(0, true) +
        written(after, ["sub", "sup"])
      );
    }
  }
  return held.length > 0
    ? sideBySide(partsOf(held))
    : // Signs that show nothing stand between a function and what it is of,
      // and between two factors.
      (formula.matches("mi, mn") ? lettersOf(formula) : formula.textContent)
        .replaceAll("\u2061", " ")
        .replaceAll(/[\u2062-\u2064]/g, "");
}

/** The writing of a line that is shown. */
export const ON_ONE_LINE: Writing = {
  formula: formulaOnOneLine,
  script: scriptOnOneLine,
};
