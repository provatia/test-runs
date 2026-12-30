/**
 * The text of an HTML as its document shows it: each paragraph, item, and row
 * on a line of its own; a tab between two cells; the number or the letter of
 * an item before it; what stands raised or lowered in characters of that kind;
 * and a sign in the place of each picture, formula, and table that is none of
 * statements.
 */
import {
  formulaOnOneLine,
  type ScriptKind,
  scriptOnOneLine,
} from "@provatia/player-components/formula-on-one-line";

import { lettersOf } from "../plain-question.ts";
import type { LeftOut } from "../reading/marks.ts";
import { isTick } from "../reading/table-rows.ts";
import { formulaIn } from "./formulas.ts";
import { behindHead, headOf } from "./heads.ts";
import { shownIn } from "./signs.ts";
import { cellsOf, isLayout, tabledIn } from "./tables.ts";

/** Something in the HTML that is no text. */
export interface Loss {
  readonly kind: LeftOut;
  /** The address of a picture, and what the document says that it shows. */
  readonly source?: string;
  readonly alt?: string | null;
  /** Which of the pictures of the RTF it is, if a word processor drew it. */
  readonly rank?: number | undefined;
}

/** What was read of an HTML. */
export interface Read {
  /** Its text, with the sign of {@link LOSS} for each of `losses`. */
  readonly text: string;
  readonly losses: readonly Loss[];
  /** How many pictures the RTF beside it has, if it has those of this. */
  readonly ranks: number;
}

/** How the words of a node are set. */
interface Setting {
  /** The names of its fonts. */
  readonly font: string;
  /** Whether its spaces and line ends are shown as they are. */
  readonly isKept: boolean;
}

/** What stands on either side of the place of a loss among those of a text. */
const HERE = "\uFFFC";

/** What stands in the text for a loss, by its place. */
export const LOSS = /\uFFFC(\d+)\uFFFC/g;

/** Where an element begins or ends a line. */
const EDGE = "\uFDD0";

/** The elements that begin a line and end one, by name or by their style. */
const LINES = [
  "address, article, aside, blockquote, caption, dd, details, div, dl, dt",
  "fieldset, figcaption, figure, footer, form, h1, h2, h3, h4, h5, h6, header",
  "hr, legend, li, main, nav, ol, p, pre, section, summary, ul",
  ":is([style*='display: block'], [style*='display: flex'])",
  "[style*='display: grid']",
].join();

/** What no page shows, or what a word processor shows beside the text. */
const UNSHOWN = [
  "script, style, template, title, [hidden]",
  // What a review deletes, and the comments on it.
  "del, .msoDel, .MsoCommentReference, [style*='mso-element:comment']",
  // What draws a formula for the eye that stands beside it in MathML.
  ".katex-html, mjx-math",
].join();

/** The elements that are pictures. */
const PICTURES = /^(?:img|picture|svg|object|video|canvas)$/;

/** What the document says that `picture` shows, unless it names a file. */
function saidOf(picture: Element): string | null {
  const said = (picture.getAttribute("alt") ?? "")
    .replaceAll(/\s+/g, " ")
    .trim();
  return said === "" || /^\w+:|\.\w{3,4}$/.test(said) ? null : said;
}

/** The style of `element`, empty for one that is not of HTML. */
function styleOf(element: Element): Partial<CSSStyleDeclaration> {
  const { style = {} } = element instanceof HTMLElement ? element : {};
  return style;
}

/** How the words of `element` stand beside those before them, if otherwise. */
function scriptOf(element: Element): ScriptKind | undefined {
  const { localName } = element;
  const { verticalAlign } = styleOf(element);
  return localName === "sup" || verticalAlign === "super"
    ? "sup"
    : localName === "sub" || verticalAlign === "sub"
      ? "sub"
      : undefined;
}

/** The fonts that the classes of a style sheet in `html` set. */
function fontsIn(html: string): ReadonlyMap<string | undefined, string> {
  return new Map(
    Array.from(
      html.matchAll(/\.([\w-]+)\s*\{[^{}]*?(?<![\w-])font-family:([^;{}]+)/g),
      ([, name = "", font = ""]) => [name, font],
    ),
  );
}

/** The lines of `text`, whose elements begin and end some at each `EDGE`. */
function linesIn(text: string): string {
  return (
    text
      .split(EDGE)
      .filter((piece) => !/^ *$/.test(piece))
      // The end of a line that ends an element shows no other.
      .map((piece) => piece.replace(/ *\n *$/, ""))
      .join("\n")
      .replaceAll(/ +/g, " ")
      .replaceAll("\u00a0", " ")
      .replaceAll(/^ +| +$/gm, "")
  );
}

/**
 * The number that `copied`, the plain text beside an HTML, has before the
 * words of `item`: a program may leave out where a list begins that it goes on
 * with.
 */
function numberIn(copied: string, item: Element): number {
  const at = copied.indexOf(item.textContent.trim().slice(0, 40));
  const before = copied.slice(Math.max(at - 9, 0), Math.max(at, 0));
  return Number(/(\d+)[.)]\s*$/.exec(before)?.[1] ?? "1");
}

/**
 * `words`, which stand raised or lowered in `element` behind the character
 * `before`. Neither the number of a line nor the whole of it stands beside
 * other words.
 */
function scripted(
  kind: ScriptKind,
  words: string,
  element: Element,
  before: string,
): string {
  const bare = words.trim();
  const own = element.closest(`${LINES}, td, th, body`)?.textContent ?? "";
  if (
    behindHead(bare) > 0 ||
    lettersOf(own.trim().slice(behindHead(own.trim()))) === lettersOf(bare) ||
    /[\n\uFFFC]/.test(bare)
  ) {
    return words;
  }
  // A raised letter is how people without its key write a degree.
  const written =
    kind === "sup" && /^o$/i.test(bare)
      ? "\u00b0"
      : scriptOnOneLine(kind, bare, before);
  return words.replace(bare, () => written);
}

/** What is read of `html`, beside which a program copied the text `copied`. */
export function readHtml(html: string, copied: string): Read {
  // The document of a parser runs no script and loads no picture.
  const { body } = new DOMParser().parseFromString(html, "text/html");
  const byClass = fontsIn(html);
  const tables = [...body.querySelectorAll("table")];
  /** Whether nothing stands beside its one table, as in a spreadsheet. */
  const isAlone =
    tables.length === 1 &&
    lettersOf(body.textContent) === lettersOf(tables[0]?.textContent ?? "");
  const losses: Loss[] = [];
  const lose = (loss: Loss) => `${HERE}${String(losses.push(loss) - 1)}${HERE}`;
  /** What each cell that is shown holds. */
  const held = new Map<Element, string>();
  /** The last number of each list. */
  const counted = new Map<Element, number>();
  // Word says in a comment before each thing it draws whether that is a
  // picture, which its RTF then has. A formula stands in a comment too, and
  // behind it a picture of it for programs that know none.
  const conditions: string[] = [];
  const isFormula = () => conditions.includes("[if !msEquation]");
  const named = (formula: string) => `${formula} ${lose({ kind: "formula" })}`;
  let isWord = false;
  let ranks = 0;
  let rank: number | undefined;
  const draw = (isPicture: boolean) => {
    rank = isPicture && !isFormula() ? ranks : undefined;
    ranks += rank === undefined ? 0 : 1;
  };

  const settingOf = (element: Element, around: Setting): Setting => {
    const style = element.getAttribute("style") ?? "";
    const [space] =
      /(?<=white-space(?:-collapse)?:\s*)[\w-]+/.exec(style) ?? [];
    const fonts = [
      styleOf(element).fontFamily,
      element.getAttribute("face"),
      byClass.get(element.classList[0]),
    ];
    return {
      font: fonts.find(Boolean) ?? around.font,
      isKept:
        element.localName === "pre" ||
        (space === undefined ? around.isKept : /^(?:pre|break)/.test(space)),
    };
  };

  const commented = (data: string): string => {
    if (/^\[if [^\]]*\]$/.test(data)) {
      conditions.push(data);
    } else if (data === "[endif]") {
      conditions.pop();
    } else if (data.startsWith("[if gte vml")) {
      isWord = true;
      draw(data.includes("<v:imagedata"));
    } else if (data.startsWith("[if gte msEquation")) {
      return named(formulaIn(data.replace(/^[^>]*>/, "")));
    }
    return "";
  };

  const worded = ({ data }: Text, { font, isKept }: Setting): string => {
    const words = isKept
      ? data.replaceAll(/\r\n?/g, "\n").replaceAll(" ", "\u00a0")
      : data.replaceAll(/[ \t]*[\r\n]\s*/g, " ");
    return shownIn(words, font).replaceAll(HERE, () =>
      lose({ kind: "picture" }),
    );
  };

  const drawn = (picture: Element): string => {
    if (!isWord) {
      draw(true);
    }
    if (isFormula()) {
      return "";
    }
    // Word's HTML has a picture as small as it stands on the page.
    const source = isWord ? "" : (picture.getAttribute("src") ?? "");
    const sign = lose({ kind: "picture", source, alt: saidOf(picture), rank });
    rank = undefined;
    return sign;
  };

  /** The item of a list, which takes the place of a list that it begins with. */
  const listed = (item: HTMLLIElement, words: string): string => {
    const { parentElement: list, firstElementChild: first } = item;
    if (list === null) {
      return words;
    }
    const last = counted.get(list);
    const number =
      item.value ||
      (last === undefined
        ? list instanceof HTMLOListElement && list.hasAttribute("start")
          ? list.start
          : numberIn(copied, item)
        : last + 1);
    counted.set(list, number);
    const isList =
      first?.matches("ol, ul") === true &&
      !/\S/.test(first.previousSibling?.textContent ?? "");
    const own = words.replace(/^[ \uFDD0]+/, "");
    return isList || own === "" ? own : headOf(item, list, number) + own;
  };

  /** The rows of `table`, or a sign for it where it is none that a text has. */
  const tabled = (table: HTMLTableElement): string => {
    const title = (table.caption && held.get(table.caption)) ?? "";
    const statements = tabledIn(table, held);
    if (statements !== undefined) {
      return [EDGE, title, EDGE, statements, EDGE].join("");
    }
    const rows = cellsOf(table, held);
    if (!isAlone && !isLayout(rows.flat())) {
      return lose({ kind: "table" });
    }
    const isSheet = isAlone && rows.every((row) => row.length > 3);
    const lines = rows.map((row) =>
      row
        .map((cell) =>
          isSheet && /^"|\n/.test(cell)
            ? `"${cell.replaceAll('"', '""')}"`
            : cell,
        )
        .join("\t"),
    );
    return [title, ...lines].map((line) => EDGE + line).join("") + EDGE;
  };

  /** The text of `node`, set as `setting` says, behind the character `before`. */
  const textOf = (node: Node, setting: Setting, before: string): string => {
    if (node instanceof Comment) {
      return commented(node.data);
    }
    if (node instanceof Text) {
      return worded(node, setting);
    }
    if (
      !(node instanceof Element) ||
      node.matches(UNSHOWN) ||
      styleOf(node).display === "none"
    ) {
      return "";
    }
    const { localName } = node;
    if (localName === "br") {
      return "\n";
    }
    if (localName === "math") {
      return named(formulaOnOneLine(node));
    }
    if (PICTURES.test(localName)) {
      return drawn(node);
    }
    const style = node.getAttribute("style") ?? "";
    const tabs = /mso-tab-count:\s*(\d+)/.exec(style)?.[1];
    if (tabs !== undefined) {
      return "\t".repeat(Number(tabs));
    }
    const own = settingOf(node, setting);
    let words = "";
    for (const child of node.childNodes) {
      words += textOf(child, own, words.at(-1) ?? before);
    }
    if (/mso-list:\s*ignore/i.test(style)) {
      // A bullet says nothing, but a tick may stand there for an answer.
      const head = words.replaceAll("\u00a0", " ").trim();
      const isCounting = /[\p{L}\p{N}]/u.test(head) && head !== "o";
      return isCounting || isTick(head) ? `${head} ` : "";
    }
    if (node.matches("td, th, caption")) {
      held.set(node, linesIn(words));
      return "";
    }
    if (node instanceof HTMLTableElement) {
      return tabled(node);
    }
    const kind = scriptOf(node);
    const said =
      kind !== undefined
        ? scripted(kind, words, node, before)
        : node instanceof HTMLLIElement
          ? listed(node, words)
          : words;
    return node.matches(LINES) ? EDGE + said + EDGE : said;
  };

  const text = linesIn(textOf(body, { font: "", isKept: false }, ""));
  return { text, losses, ranks };
}
