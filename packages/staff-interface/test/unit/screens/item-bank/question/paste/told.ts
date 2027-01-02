/** What tests of pasted questions paste, and how they tell what was read. */
import { pastedFrom } from "../../../../../../src/screens/item-bank/question/paste/clipboard/clipboard.ts";
import type { Block } from "../../../../../../src/screens/item-bank/question/paste/reading/blocks.ts";
import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";

/** A block that was read as a question. */
type Asking = Extract<Block, { kind: "question" }>;

/**
 * The options of a question, with their points where it has those, and the
 * right one; or its columns, and its statements, each with the right one; a
 * question mark for what is open, with what was stated in its place.
 */
function answersOf({ question, unclear = "" }: Asking): readonly string[] {
  const { options, judged, right } = question;
  const open = `? ${unclear}`.trim();
  if (judged !== undefined) {
    const { columns, statements } = judged;
    const nameOf = (right: string | undefined) =>
      columns.find(({ id }) => id === right)?.text ?? "?";
    return [
      columns.map(({ text }) => text).join("/"),
      statements.map((each) => `${each.text} ${nameOf(each.right)}`).join(", "),
      ...(unclear === "" ? [] : [open]),
    ];
  }
  return options.length === 0
    ? ["essay"]
    : [
        options
          .map(({ id, text, points }) =>
            [id, text, ...(points === undefined ? [] : [points])].join(" "),
          )
          .join(", "),
        right.join(" ") || open,
      ];
}

/**
 * `block` in one line: its text and its answers, or that it is an essay; its
 * guide; its explanation after a \u2192, and what is lost.
 */
export function told(block: Block): string {
  if (block.kind === "unread") {
    return block.lacksHeadings === true
      ? "without headings"
      : `unread: ${block.start}`;
  }
  const { text, guide, explanation } = block.question;
  return [
    text,
    ...answersOf(block),
    ...(guide === undefined ? [] : [guide]),
    ...(explanation === undefined ? [] : [`\u2192 ${explanation}`]),
    ...block.leftOut,
  ].join(" | ");
}

/** What is read of `lines`, each block as {@link told} has it. */
export function read(...lines: readonly string[]): readonly string[] {
  return blocksOf(lines.join("\n")).map(told);
}

/** The marks of the interface in English. */
const MARKS = {
  picture: "[picture]",
  formula: "[formula]",
  table: "[table]",
  strike: "strike",
  color: "colour",
};

/** What a program puts on the clipboard beside its HTML. */
interface Beside {
  readonly text?: string;
  readonly rtf?: string;
}

/** What is pasted as `html`, whose first picture has the number `first`. */
export function pasted(
  html: string,
  { text = "", rtf = "" }: Beside = {},
  first = 1,
): ReturnType<typeof pastedFrom> {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  data.setData("text/html", html);
  data.setData("text/rtf", rtf);
  return pastedFrom(data, MARKS, first);
}

/** The HTML of the picture `data`, a PNG in base 64, held in its address. */
export function held(data: string, alt = ""): string {
  return `<img src="data:image/png;base64,${data}" alt="${alt}">`;
}

/** A red and a blue picture of one pixel each, in base 64. */
export const RED =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mM4oSECAALAAQU6AZO3AAAAAElFTkSuQmCC";
export const BLUE =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mMQ0TgBAAFYAQU6H8+JAAAAAElFTkSuQmCC";
