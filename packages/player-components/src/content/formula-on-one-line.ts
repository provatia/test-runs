/**
 * A formula of MathML as people type it on one line, such as `1/2`, `x^2`, or
 * `√(a+b)`, where only text can stand for it. The assessment platform writes it
 * so as well, in the title it makes of a question, by which the staff interface
 * knows that title again: `crates/provatia-authoring/tests/formulas.json` holds
 * both to one form.
 */

/** The elements that only hold others side by side. */
const ROWS = "mrow, mstyle, mpadded";

/** The elements that write one thing above or below another. */
const SCRIPTS = ["msub", "msup", "msubsup", "munder", "mover", "munderover"];

/** A part of a formula. */
interface Part {
  /** The name of its element. */
  readonly kind: string;
  /** It on one line. */
  readonly line: string;
}

/**
 * `parts`, which stand side by side, on one line. What would read as one is
 * apart: two numbers, a fraction and a letter, and a script and a letter that
 * follows its own.
 */
function sideBySide(parts: readonly Part[]): string {
  let line = "";
  let last = "";
  for (const { kind, line: next } of parts) {
    const before = Array.from(line).at(-1) ?? "";
    const after = Array.from(next)[0] ?? "";
    const areBoth = (what: RegExp) => what.test(before) && what.test(after);
    const areApart =
      areBoth(/\p{N}/u) ||
      ([last, kind].includes("mfrac")
        ? areBoth(/[\p{Alphabetic}\p{N}]/u)
        : SCRIPTS.includes(last) && areBoth(/\p{Alphabetic}/u));
    line += areApart ? ` ${next}` : next;
    last = kind;
  }
  return line;
}

/** Whether the first of `parts` opens a bracket that the last closes. */
function areInBrackets(parts: readonly Part[]): boolean {
  let open = 0;
  return parts.every(({ kind, line }, index) => {
    const sign = kind === "mo" ? line : "";
    open += sign === "(" ? 1 : sign === ")" ? -1 : 0;
    return open > 0 || index === parts.length - 1;
  });
}

/** `parts` on one line, in brackets where nothing else holds them together. */
function asOne(parts: readonly Part[]): string {
  const line = sideBySide(parts);
  const isOne =
    parts.length > 1
      ? areInBrackets(parts)
      : parts[0]?.kind !== "mfrac" && !/\s/.test(line.trim());
  return isOne ? line : `(${line})`;
}

/** `elements`, with what the rows among them hold in their place. */
function flat(elements: readonly Element[]): readonly Element[] {
  return elements.flatMap((element) =>
    element.matches(ROWS) ? flat([...element.children]) : [element],
  );
}

/**
 * `formula`, a `math` element or a part of one, on one line, without what
 * annotates it.
 */
export function formulaOnOneLine(formula: Element): string {
  const held = [...formula.children];
  const partsOf = (elements: readonly Element[]) =>
    flat(elements).map((element) => ({
      kind: element.localName,
      line: formulaOnOneLine(element),
    }));
  const one = (index: number) => asOne(partsOf(held.slice(index, index + 1)));
  /** What stands above or below, after `sign` unless it is a sign itself. */
  const script = (sign: string, index: number) =>
    (held[index]?.localName === "mo" ? "" : sign) + one(index);
  switch (formula.localName) {
    case "annotation":
    case "annotation-xml":
      return "";
    case "mspace":
      return " ";
    case "mtable":
      return held.map(formulaOnOneLine).join("; ");
    case "mtr":
      return held.map(formulaOnOneLine).join(" ");
    case "mfenced":
      return `(${held.map(formulaOnOneLine).join(",")})`;
    case "msqrt":
      return `√${asOne(partsOf(held))}`;
    case "mroot":
      return `${one(0)}^(1/${one(1)})`;
    case "mfrac":
      return `${one(0)}/${one(1)}`;
    case "msub":
    case "munder":
      return one(0) + script("_", 1);
    case "msup":
    case "mover":
      return one(0) + script("^", 1);
    case "msubsup":
    case "munderover":
      return one(0) + script("_", 1) + script("^", 2);
  }
  return held.length > 0
    ? sideBySide(partsOf(held))
    : // Signs that show nothing stand between a function and what it is of,
      // and between two factors.
      formula.textContent
        .replaceAll("\u2061", " ")
        .replaceAll(/[\u2062-\u2064]/g, "");
}
