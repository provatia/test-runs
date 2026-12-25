/**
 * What an author pastes: a text with a mark where a picture, a formula, or a
 * table stood, and the pictures that came with it. The plain text a program
 * copies has its numbers and letters, which its HTML has not in every program;
 * the HTML alone says what else there was, and beside which words; and the
 * bytes of a picture stand in the HTML, or in the RTF.
 */
import { lettersOf } from "./plain-question.ts";
import {
  ANSWER,
  BETWEEN,
  EXPLANATION,
  type LeftOut,
  LETTERED,
  NUMBERED,
} from "./reading.ts";
import { picturesIn } from "./rtf.ts";

/** What stands in the text for each thing that is no text. */
export type Marks = Readonly<Record<LeftOut, string>>;

/** A picture that came with a text. */
export interface Brought {
  /** The number in its mark. */
  readonly number: number;
  readonly file: File;
  /** What its document says that it shows, `null` where it says nothing. */
  readonly alt: string | null;
}

/** What is pasted. */
export interface Pasted {
  readonly text: string;
  readonly pictures: readonly Brought[];
}

/** Something in the HTML that is no text. */
interface Loss {
  readonly kind: LeftOut;
  /** How many letters and digits the HTML has before it. */
  readonly after: number;
  /** The address of a picture, and what the document says of it. */
  readonly source?: string;
  readonly alt?: string | null;
  /** Which of the pictures of the RTF it is, if that has it. */
  readonly rank?: number | undefined;
  /** Where the words of its line stand, if it is a picture. */
  words?: "none" | "behind" | "before";
}

/** What was read of an HTML. */
interface Read {
  /** Whether it is the cells of a spreadsheet. */
  readonly isSheet: boolean;
  /** Its letters and digits. */
  readonly letters: string;
  readonly losses: readonly Loss[];
  /** How many pictures the RTF beside it has, if it has those of this. */
  readonly ranks: number;
}

/**
 * The letters and digits that may stand in the HTML before the words of a
 * line and not in them, such as the number of a list that is text there.
 */
const SKIPPED = 8;

/** What stands for a picture in a line of the HTML. */
const HERE = "\uFFFC";

/** The elements that begin a line and end one. */
const LINES = /^(?:p|div|li|table|tr|td|th|h[1-6]|br)$/;

/** The elements that are pictures. */
const PICTURES = /^(?:img|picture|svg|object|video|canvas|v:imagedata)$/;

/** A number, or the letter of an option, that has no words behind it. */
const WORDLESS = /^\(?(?:\d{1,3}|[A-Za-z])[.)]$/;

/** Where `line` begins behind its number, or the letter of its option. */
function behindHead(line: string): number {
  return (NUMBERED.exec(line) ?? LETTERED.exec(line))?.[0].length ?? 0;
}

/** The letters and digits of `line` behind its number or its letter. */
function wordsOf(line: string): string {
  return lettersOf(line.slice(behindHead(line)));
}

/** Where what `line` says begins, behind the name of an explanation too. */
function startOf(line: string): number {
  const [name, end] = EXPLANATION.exec(line) ?? [];
  return end === undefined ? behindHead(line) : (name?.length ?? 0);
}

/**
 * Where something stands in `line` that has `count` letters and digits of its
 * words before it: behind the word they end in, or before the next one.
 */
function placeIn(line: string, count: number, isBeforeNext: boolean): number {
  let at = behindHead(line);
  let left = count;
  for (const character of line.slice(at)) {
    const { length } = lettersOf(character);
    if (left <= 0 && (isBeforeNext ? length > 0 : /\s/.test(character))) {
      break;
    }
    left -= length;
    at += character.length;
  }
  return isBeforeNext ? at : line.slice(0, at).trimEnd().length;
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

/** What the document says that `picture` shows, unless it names a file. */
function saidOf(picture: Element): string | null {
  const said = (picture.getAttribute("alt") ?? "")
    .replaceAll(/\s+/g, " ")
    .trim();
  return said === "" || /^\w+:|\.\w{3,4}$/.test(said) ? null : said;
}

/** What `html` holds beside its words, and where. */
function readHtml(html: string): Read {
  // The document of a parser runs no script and loads no picture.
  const { body } = new DOMParser().parseFromString(html, "text/html");
  const tables = [...body.querySelectorAll("table")];
  const isSheet =
    tables.length === 1 &&
    lettersOf(body.textContent) === lettersOf(tables[0]?.textContent ?? "");
  const left = new Set(
    isSheet ? [] : tables.filter((table) => !isLayout(table)),
  );
  const losses: Loss[] = [];
  let letters = "";
  // Word shows a picture of a formula to programs that know none, between
  // comments that say so.
  let isFormula = false;
  // Word says in a comment before each thing it draws whether that is a
  // picture, which its RTF then has. Another program draws nothing else.
  let ranks = 0;
  let rank: number | undefined;
  let isWord = false;
  const draws = (isPicture: boolean) => {
    rank = isPicture && !isFormula ? ranks : undefined;
    ranks += rank === undefined ? 0 : 1;
  };
  /** The line that is being read, and the pictures in it. */
  let line = "";
  let held: Loss[] = [];
  const endLine = () => {
    // Options that stand on one line are a line each.
    for (const piece of line.split(BETWEEN)) {
      const parts = piece.trimStart().split(HERE);
      for (const index of parts.keys()) {
        const loss = index === 0 ? undefined : held.shift();
        if (loss !== undefined) {
          loss.words =
            wordsOf(parts.slice(0, index).join("")) !== ""
              ? "before"
              : lettersOf(parts.slice(index).join("")) === ""
                ? "none"
                : "behind";
        }
      }
    }
    line = "";
    held = [];
  };
  const walk = (node: Node) => {
    if (node instanceof Comment) {
      if (node.data.startsWith("[if !msEquation]")) {
        isFormula = true;
        losses.push({ kind: "formula", after: letters.length });
      } else if (node.data.startsWith("[endif]")) {
        isFormula = false;
      } else if (node.data.startsWith("[if gte vml")) {
        isWord = true;
        draws(node.data.includes("<v:imagedata"));
      }
      return;
    }
    if (node instanceof Text) {
      letters += lettersOf(node.data);
      line += node.data.replaceAll("\n", " ");
      return;
    }
    if (!(node instanceof Element)) {
      return;
    }
    const { localName } = node;
    if (/^(?:style|script|title)$/i.test(localName)) {
      return;
    }
    if (localName === "math") {
      losses.push({ kind: "formula", after: letters.length });
      letters += lettersOf(node.textContent);
      return;
    }
    if (PICTURES.test(localName)) {
      if (!isWord || localName === "v:imagedata") {
        draws(true);
      }
      if (!isFormula) {
        const loss: Loss = {
          kind: "picture",
          after: letters.length,
          source: node.getAttribute("src") ?? "",
          alt: saidOf(node),
          rank,
        };
        losses.push(loss);
        held.push(loss);
        line += HERE;
        rank = undefined;
      }
      return;
    }
    const isLine = LINES.test(localName);
    if (isLine) {
      endLine();
    }
    node.childNodes.forEach(walk);
    if (isLine) {
      endLine();
    }
    if (node instanceof HTMLTableElement && left.has(node)) {
      losses.push({ kind: "table", after: letters.length });
    }
  };
  walk(body);
  endLine();
  return { isSheet, letters, losses, ranks };
}

/** The picture that the address `source` holds, if it is a PNG or a JPEG. */
function heldIn(source: string): File | undefined {
  const [head, type = ""] =
    /^data:(image\/(?:png|jpeg));base64,/.exec(source) ?? [];
  if (head === undefined) {
    return undefined;
  }
  try {
    const bytes = Uint8Array.from(
      atob(source.slice(head.length)),
      (byte) => byte.codePointAt(0) ?? 0,
    );
    return new File([bytes], type, { type });
  } catch {
    // The address is cut off, or holds something else.
    return undefined;
  }
}

/**
 * `text`, as a program copied it beside an HTML, with what `markOf` gives for
 * each thing that is no text. A picture stands where the document has it:
 * between the words of a line, behind the letter of an option that has none,
 * or on a line of its own, of the next question where one ends before it. A
 * formula and a table stand at the end of the line they were in or after, or
 * of the next where that one is an answer.
 */
function marked(
  text: string,
  { isSheet, letters, losses }: Read,
  markOf: (loss: Loss) => string,
): string {
  const lines = text
    .split(/\r?\n/)
    .flatMap((line) => (isSheet ? line : line.split(BETWEEN)))
    .map((line) => (isSheet ? line : line.trim()));
  // The HTML of a list may lack the numbers and letters the text has, so the
  // words of each line are sought in it, one line after the other.
  let read = 0;
  const found = lines.flatMap((line, index) => {
    const words = wordsOf(line);
    const start = words === "" ? -1 : letters.indexOf(words, read);
    if (start < 0 || (start - read > SKIPPED && words.length <= SKIPPED)) {
      return [];
    }
    read = start + words.length;
    return [{ index, start }];
  });
  const first = found[0]?.index ?? 0;
  const puts: { line: number; at: number; words: string }[] = [];
  /** Puts `words` into the line `line`, before its character `at`. */
  const put = (line: number, words: string, at = lines[line]?.length ?? 0) => {
    puts.push({ line, at, words });
  };
  const emptied = new Set<number>();
  /** The pictures that have a line of their own, by the line before them. */
  const alone = new Map<number, Loss[]>();
  for (const loss of losses) {
    const place = found.findLastIndex(({ start }) => start < loss.after);
    const { index = first, start = 0 } = found[place] ?? {};
    const next = found[place + 1]?.index;
    const line = lines[index] ?? "";
    const count = loss.after - start;
    if (loss.words === "none" && !isSheet) {
      alone.set(place, [...(alone.get(place) ?? []), loss]);
    } else if (loss.words === "behind" && count < wordsOf(line).length) {
      put(index, `${markOf(loss)} `, placeIn(line, count, true));
    } else if (loss.words === "behind" && next !== undefined) {
      put(next, `${markOf(loss)} `, startOf(lines[next] ?? ""));
    } else if (loss.words === undefined) {
      put(ANSWER.test(line) ? (next ?? index) : index, ` ${markOf(loss)}`);
    } else {
      put(index, ` ${markOf(loss)}`, placeIn(line, count, false));
    }
  }
  for (const [place, pictures] of alone) {
    const index = found[place]?.index ?? -1;
    const line = lines[index] ?? "";
    const end = found[place + 1]?.index ?? lines.length;
    const wordless = [...lines.keys()].filter(
      (each) => each > index && each < end && WORDLESS.test(lines[each] ?? ""),
    );
    // The last pictures are those of the options, and stand behind them.
    const ahead = Math.max(pictures.length - wordless.length, 0);
    const next = wordless[0] ?? end;
    const following = lines[next];
    const isOfNext =
      following !== undefined &&
      (index < 0 ||
        ANSWER.test(line) ||
        (LETTERED.test(line) && NUMBERED.test(following)));
    for (const [order, picture] of pictures.entries()) {
      const mark = markOf(picture);
      const option = wordless[order - ahead];
      if (option !== undefined) {
        put(option, ` ${mark}`);
      } else if (isOfNext) {
        put(next, `${mark}\n`, startOf(following));
      } else {
        put(Math.max(index, 0), `\n${mark}`);
        // Where the document has a picture, the text may have an empty line.
        if (index >= 0 && lines[index + 1] === "") {
          emptied.add(index + 1);
        }
      }
    }
  }
  puts.sort((one, other) => one.line - other.line || one.at - other.at);
  for (const { line, at, words } of puts.toReversed()) {
    const whole = lines[line] ?? "";
    lines[line] = `${whole.slice(0, at)}${words}${whole.slice(at)}`.trimStart();
  }
  return lines.filter((_line, index) => !emptied.has(index)).join("\n");
}

/** Whether `text` says no more than the names of `files`. */
function isOnly(text: string, files: readonly File[]): boolean {
  return text
    .split(/[\r\n]+/)
    .map((line) => line.trim())
    .every((line) => line === "" || files.some(({ name }) => name === line));
}

/**
 * What `data` brings, with the marks `marks`, of which each of a picture that
 * came with it has a number, from `first` on. A picture beside words is
 * another copy of them, as a spreadsheet makes one.
 */
export function pastedFrom(
  data: DataTransfer,
  marks: Marks,
  first: number,
): Pasted {
  const text = data.getData("text/plain");
  const pictures: Brought[] = [];
  const bring = (file: File, alt: string | null) => {
    const number = first + pictures.length;
    pictures.push({ number, file, alt });
    return marks.picture.replace("]", ` ${String(number)}]`);
  };
  const files = [...data.files].filter(({ type }) => type.startsWith("image/"));
  if (files.length > 0 && isOnly(text, files)) {
    return {
      text: files.map((file) => bring(file, null)).join("\n"),
      pictures,
    };
  }
  const read = readHtml(data.getData("text/html"));
  if (read.losses.length === 0) {
    return { text, pictures };
  }
  const inRtf = read.ranks === 0 ? [] : picturesIn(data.getData("text/rtf"));
  // Pictures that are not all there are not told apart.
  const isWhole = inRtf.length === read.ranks;
  const theirs = new Map(
    read.losses.map((loss) => {
      const file =
        heldIn(loss.source ?? "") ??
        (isWhole ? inRtf[loss.rank ?? -1] : undefined);
      return [
        loss,
        file === undefined ? marks[loss.kind] : bring(file, loss.alt ?? null),
      ];
    }),
  );
  return {
    text: marked(text, read, (loss) => theirs.get(loss) ?? ""),
    pictures,
  };
}
