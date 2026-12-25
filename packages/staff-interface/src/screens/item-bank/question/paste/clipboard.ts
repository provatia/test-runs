/**
 * The text of what an author pastes, with a mark where a picture, a formula,
 * or a table was left out. The plain text a program copies has its numbers
 * and letters, which its HTML has not in every program; the HTML alone says
 * what else there was, and beside which words.
 */
import {
  ANSWER,
  EXPLANATION,
  type LeftOut,
  LETTERED,
  NUMBERED,
} from "./reading.ts";

/** What stands in the text for each thing left out. */
export type Marks = Readonly<Record<LeftOut, string>>;

/** Something left out. */
interface Loss {
  readonly kind: LeftOut;
  /** How many letters and digits the HTML has before it. */
  readonly after: number;
}

/**
 * The letters and digits that may stand in the HTML before the words of a
 * line and not in them, such as the number of a list that is text there.
 */
const SKIPPED = 8;

/** The letters and digits of `text`, which every program copies alike. */
function lettersOf(text: string): string {
  return text.replaceAll(/[^\p{L}\p{N}]/gu, "");
}

/**
 * Whether `table` only sets out options, answers, or explanations beside one
 * another. A cell that names one and holds none may head a table of a question.
 */
function isLayout(table: Element): boolean {
  return [...table.querySelectorAll("td, th")].some(({ textContent }) => {
    const text = textContent.trim();
    return (
      LETTERED.test(text) ||
      ANSWER.test(text) ||
      Boolean(EXPLANATION.exec(text)?.[1])
    );
  });
}

/** The letters and digits of `html`, and what a plain text of it lacks. */
function readHtml(html: string): {
  readonly letters: string;
  readonly losses: readonly Loss[];
} {
  // The document of a parser runs no script and loads no picture.
  const { body } = new DOMParser().parseFromString(html, "text/html");
  const tables = [...body.querySelectorAll("table")];
  if (
    tables.length === 1 &&
    lettersOf(body.textContent) === lettersOf(tables[0]?.textContent ?? "")
  ) {
    // The cells of a spreadsheet are the text.
    tables.length = 0;
  }
  const left = new Set(tables.filter((table) => !isLayout(table)));
  const losses: Loss[] = [];
  let letters = "";
  // Word shows a picture of a formula to programs that know none, between
  // comments that say so.
  let isFormula = false;
  const lose = (kind: LeftOut) => {
    losses.push({ kind, after: letters.length });
  };
  const walk = (node: Node) => {
    if (node instanceof Comment) {
      if (node.data.startsWith("[if !msEquation]")) {
        isFormula = true;
        lose("formula");
      } else if (node.data.startsWith("[endif]")) {
        isFormula = false;
      }
    } else if (node instanceof Text) {
      letters += lettersOf(node.data);
    } else if (node instanceof Element) {
      if (/^(style|script|title)$/i.test(node.localName)) {
        return;
      }
      if (node.localName === "math") {
        lose("formula");
        letters += lettersOf(node.textContent);
        return;
      }
      if (/^(img|picture|svg|object|video|canvas)$/.test(node.localName)) {
        if (!isFormula) {
          lose("picture");
        }
        return;
      }
      node.childNodes.forEach(walk);
      if (node instanceof HTMLTableElement && left.has(node)) {
        lose("table");
      }
    }
  };
  walk(body);
  return { letters, losses };
}

/**
 * `text`, as a program copied it beside `html`, with a mark of `marks` where
 * something was left out: at the end of the line it stood in or after, or of
 * the next where that one is the answer of a question.
 */
export function markedText(text: string, html: string, marks: Marks): string {
  const { letters, losses } = readHtml(html);
  const lines = text.split(/\r?\n/);
  // The HTML of a list may lack the numbers and letters the text has, so the
  // words of each line are sought in it, one line after the other.
  let read = 0;
  const found = lines.flatMap((line, index) => {
    const words = lettersOf(line.replace(NUMBERED, "").replace(LETTERED, ""));
    const start = words === "" ? -1 : letters.indexOf(words, read);
    if (start < 0 || (start - read > SKIPPED && words.length <= SKIPPED)) {
      return [];
    }
    read = start + words.length;
    return [{ index, start }];
  });
  for (const { kind, after } of losses) {
    const place = Math.max(
      found.findLastIndex(({ start }) => start < after),
      0,
    );
    const isAnswer = ANSWER.test(lines[found[place]?.index ?? 0] ?? "");
    const { index } = found[isAnswer ? place + 1 : place] ??
      found[place] ?? { index: 0 };
    lines[index] = `${lines[index] ?? ""} ${marks[kind]}`.trimStart();
  }
  return lines.join("\n");
}
