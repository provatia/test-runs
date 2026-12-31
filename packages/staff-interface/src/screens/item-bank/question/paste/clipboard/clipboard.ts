/**
 * What an author pastes: a text with a mark where a picture, a formula, or a
 * table stood, and the pictures that came with it. The HTML that a program
 * copies beside its text says all of it, and the bytes of a picture stand in
 * it or in the RTF.
 */
import { marksOf, unsigned, withMarks } from "../marked.ts";
import { ANSWER, EXPLAINED } from "../reading/answers.ts";
import type { LeftOut } from "../reading/marks.ts";
import { LETTERED, NUMBERED, piecesOf } from "../reading/options.ts";
import { behindHead } from "./heads.ts";
import { type Loss, LOSS, readHtml } from "./html.ts";
import { picturesIn } from "./rtf.ts";
import { shownIn, SPACE } from "./signs.ts";

/**
 * What stands in the text for each thing that is no text, and the names of the
 * marks around words of a look that no question can have.
 */
export type Marks = Readonly<
  Record<Exclude<LeftOut, "look" | "marked">, string>
>;

/** A picture that came with a text. */
export interface Brought {
  /** The number in its mark. */
  readonly number: number;
  readonly file: File;
  /** What its document says that it shows, `null` where it says nothing. */
  readonly alt: string | null;
}

export interface Pasted {
  readonly text: string;
  readonly pictures: readonly Brought[];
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

/** Whether `text` says no more than the names of `files`. */
function isOnly(text: string, files: readonly File[]): boolean {
  return text
    .split(/[\r\n]+/)
    .map((line) => line.trim())
    .every((line) => line === "" || files.some(({ name }) => name === line));
}

/** How many lines of `text` begin with the letter of an option. */
function optionsIn(text: string): number {
  return text.split("\n").filter((line) => LETTERED.test(line.trim())).length;
}

/**
 * `text` with the lines of pictures alone in the next question where one ends
 * before them: behind the line of its answer, or its last option.
 */
function placed(text: string): string {
  const lines = text.split("\n");
  const says = (line: string) => line.replaceAll(LOSS, "").trim() !== "";
  for (const [index, line] of lines.entries()) {
    if (line === "" || says(line)) {
      continue;
    }
    const before = lines.slice(0, index).map(unsigned).findLast(says);
    const last = before?.split(EXPLAINED).flatMap(piecesOf).at(-1)?.trim();
    const next = lines.findIndex((each, at) => at > index && says(each));
    const { [next]: following = "" } = lines;
    if (
      next !== -1 &&
      (before === undefined ||
        last === undefined ||
        ANSWER.test(last) ||
        ((LETTERED.test(last) || before.includes("\t")) &&
          NUMBERED.test(following)))
    ) {
      const at = behindHead(following);
      lines[index] = "";
      lines[next] = `${following.slice(0, at)}${line}\n${following.slice(at)}`;
    }
  }
  return lines.join("\n");
}

/**
 * The plain text `copied`, with the signs that Word sets in fonts of their own,
 * of which only a tick, a cross, a bullet, and the space are certain without
 * the font.
 */
function plain(copied: string, marks: Marks): string {
  return copied
    .replaceAll("\uFFFC", marks.picture)
    .replaceAll(/[\uf0fb-\uf0fe]/g, (sign) => shownIn(sign, "Wingdings"))
    .replaceAll("\uf0b7", "\u2022")
    .replaceAll(SPACE, " ");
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
  const copied = data.getData("text/plain");
  const pictures: Brought[] = [];
  const bring = (file: File, alt: string | null) => {
    const number = first + pictures.length;
    pictures.push({ number, file, alt });
    return marks.picture.replace("]", ` ${String(number)}]`);
  };
  const files = [...data.files].filter(({ type }) => type.startsWith("image/"));
  if (files.length > 0 && isOnly(copied, files)) {
    return {
      text: files.map((file) => bring(file, null)).join("\n"),
      pictures,
    };
  }
  const html = data.getData("text/html");
  const { text, losses, ranks } = readHtml(html, copied);
  const bare = unsigned(text);
  // A page may set its options apart by a style, which Firefox does not copy.
  const isRunOn =
    losses.length === 0 &&
    !/\bstyle\s*=/.test(html) &&
    optionsIn(bare) < optionsIn(copied);
  if (bare.trim() === "" || isRunOn) {
    return { text: plain(copied, marks), pictures };
  }
  const inRtf = ranks === 0 ? [] : picturesIn(data.getData("text/rtf"));
  // Pictures that are not all there are not told apart.
  const isWhole = inRtf.length === ranks;
  const markOf = ({ kind, source = "", rank = -1, alt = null }: Loss) => {
    const file = heldIn(source) ?? (isWhole ? inRtf[rank] : undefined);
    return file === undefined ? marks[kind] : bring(file, alt);
  };
  const said = placed(text)
    // A table that is left out is named where the line before it ends.
    .replaceAll(/\s*\uFFFC(\d+)\uFFFC/g, (mark, place: string) =>
      losses[Number(place)]?.kind === "table" ? mark.trimStart() : mark,
    )
    .replaceAll(
      / *\uFFFC(\d+)\uFFFC *(?=([\uFFFC\n\t.,;:?!)"]|$)?)/g,
      (_mark, place: string, end?: string) => {
        const { [Number(place)]: loss } = losses;
        const mark = loss === undefined ? "" : ` ${markOf(loss)}`;
        return end === undefined ? `${mark} ` : mark;
      },
    )
    .replaceAll(/(?<=^|\n|\t) | (?=\n|\t|$)/g, "")
    .replaceAll(/^\n+|\n+$/g, "");
  return { text: withMarks(said, marksOf(marks)), pictures };
}
