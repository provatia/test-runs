/**
 * The formulas of a word processor. Its HTML has each in the markup of its
 * documents (ECMA-376, Part 1, 22.1 "Math"), which this writes in MathML, and
 * so on one line as any other formula.
 */
import { formulaOnOneLine } from "@provatia/player-components/formula-on-one-line";

const MATHML = "http://www.w3.org/1998/Math/MathML";

/** What a formula is made of: a number, the name of a function, or one sign. */
const TOKEN =
  /\d+(?:[.,]\d+)*|(?:arc)?(?:cos|cot|csc|sec|sin|tan)h?|exp|lim|ln|log|max|min|\p{L}\p{M}*|\S/gu;

/** The element `name` of MathML that holds `parts`. */
function made(name: string, ...parts: readonly (Element | string)[]): Element {
  const element = document.createElementNS(MATHML, name);
  element.append(...parts);
  return element;
}

/** The numbers, letters, and signs of `words`. */
function tokensOf(words: string): readonly Element[] {
  return (words.match(TOKEN) ?? []).map((token) =>
    made(/^\d/.test(token) ? "mn" : /^\p{L}/u.test(token) ? "mi" : "mo", token),
  );
}

/** What `element` holds, without what only says how its words are set. */
function heldBy(element: Element): readonly ChildNode[] {
  return [...element.childNodes].flatMap((node) =>
    node instanceof Element && !node.localName.startsWith("m:")
      ? heldBy(node)
      : [node],
  );
}

/** The part of a formula that `part` is, in MathML. */
function partOf(part: Element): Element {
  /** What `element` holds, one beside the other. Runs of words are one. */
  const rowOf = (element: Element) => {
    const row = made("mrow");
    let words = "";
    for (const node of heldBy(element)) {
      if (!(node instanceof Element) || node.localName === "m:r") {
        words += node instanceof Comment ? "" : (node.textContent ?? "");
      } else if (!node.localName.endsWith("pr")) {
        row.append(...tokensOf(words), partOf(node));
        words = "";
      }
    }
    row.append(...tokensOf(words));
    return row;
  };
  const held = heldBy(part).filter((node) => node instanceof Element);
  const all = (name: string) =>
    held.filter(({ localName }) => localName === `m:${name}`).map(rowOf);
  const one = (name: string) => all(name)[0] ?? made("mrow");
  /** What the property `name` says, or else `otherwise`. */
  const set = (name: string, otherwise: string) => {
    const own = held.find(({ localName }) => localName.endsWith("pr"));
    const [property] = own?.getElementsByTagName(`m:${name}`) ?? [];
    return property?.getAttribute("m:val") ?? otherwise;
  };
  /** `base` with those of its scripts that say something. */
  const scripted = (base: Element) => {
    const [sub, sup] = [one("sub"), one("sup")];
    const kind = `m${sub.textContent && "sub"}${sup.textContent && "sup"}`;
    return kind === "m"
      ? base
      : made(kind, base, ...[sub, sup].filter((each) => each.textContent));
  };
  switch (part.localName.slice(2)) {
    case "f": {
      const fraction = made("mfrac", one("num"), one("den"));
      const isBare = set("type", "bar") === "noBar";
      fraction.setAttribute("linethickness", isBare ? "0" : "1");
      return fraction;
    }
    case "rad":
      return one("deg").textContent
        ? made("mroot", one("e"), one("deg"))
        : made("msqrt", one("e"));
    case "ssub":
    case "ssup":
    case "ssubsup":
      return scripted(one("e"));
    case "spre":
      return made("mrow", scripted(made("mrow")), one("e"));
    case "nary": {
      const sign = scripted(made("mo", set("chr", "\u222b")));
      return made("mrow", sign, made("mspace"), one("e"));
    }
    case "func":
      return made("mrow", one("fname"), made("mspace"), one("e"));
    case "limlow":
      return made("msub", one("e"), one("lim"));
    case "limupp":
      return made("msup", one("e"), one("lim"));
    case "acc":
      return made("mover", one("e"), made("mo", set("chr", "\u0302")));
    case "bar":
      return set("pos", "bot") === "top"
        ? made("mover", one("e"), made("mo", "\u0305"))
        : made("munder", one("e"), made("mo", "\u0332"));
    case "d":
      return made(
        "mrow",
        made("mo", set("begchr", "(")),
        ...all("e").flatMap((each, index) =>
          index === 0 ? [each] : [made("mo", set("sepchr", "|")), each],
        ),
        made("mo", set("endchr", ")")),
      );
    case "m":
      return made(
        "mtable",
        ...held
          .filter(({ localName }) => localName === "m:mr")
          .map((row) => made("mtr", ...rowOf(row).children)),
      );
    case "eqarr":
      return made("mtable", ...all("e"));
  }
  return rowOf(part);
}

/** The formula that a word processor writes as `markup`, on one line. */
export function formulaIn(markup: string): string {
  const { body } = new DOMParser().parseFromString(markup, "text/html");
  return formulaOnOneLine(made("math", partOf(body)));
}
