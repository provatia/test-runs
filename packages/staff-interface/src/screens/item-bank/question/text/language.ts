/**
 * The language of the words of a text, where it is another than the text's:
 * what the author gives them, and what Arabic letters give away.
 */
import { directionOf } from "@provatia/player-components/direction";
import { isHistoryTransaction } from "prosemirror-history";
import { Fragment, type Mark, type Node, Slice } from "prosemirror-model";
import {
  type Command,
  type EditorState,
  Plugin,
  type Transaction,
} from "prosemirror-state";

import type { Stated } from "./markup.ts";

/** A part of a text, from one position to another. */
interface Range {
  readonly from: number;
  readonly to: number;
}

/** What the markup of `language`, a BCP 47 tag, states. */
function stating(language: string): Stated {
  return { "xml:lang": language, dir: directionOf(language) };
}

/** The language that `stated` states, if it states one. */
function languageIn(stated: Stated | undefined): string | undefined {
  return stated?.["xml:lang"];
}

/** What a paragraph states of its language. */
function statedBy({ attrs }: Node): Stated {
  return attrs["stated"] as Stated;
}

/** The mark of the language among `marks`, if there is one. */
export function languageMark(marks: readonly Mark[] = []): Mark | undefined {
  return marks.find(({ type }) => type.name === "language");
}

/** The mark of words in the language that `stated` states, in `text`. */
function markOf(stated: Stated, { type: { schema } }: Node): Mark {
  return schema.mark("language", { stated });
}

/**
 * The mark of the language of `words`, their own or that of `paragraph`,
 * which they stand in; none where neither states one.
 */
export function languageOn(words: Node, paragraph: Node): Mark | undefined {
  const stated = statedBy(paragraph);
  return (
    languageMark(words.marks) ??
    (languageIn(stated) === undefined ? undefined : markOf(stated, paragraph))
  );
}

/**
 * The locale of `language`, the tag of a text, or `undefined` where `Intl`
 * takes it for none, as it does the `x-school` that an imported item may
 * state.
 */
export function localeOf(language: string): Intl.Locale | undefined {
  try {
    return new Intl.Locale(language);
  } catch {
    return undefined;
  }
}

/**
 * `range` of the text `text` without the white space at its ends, empty where
 * it holds nothing else.
 */
export function trimmed(text: string, { from, to }: Range): Range {
  const words = text.slice(from, to);
  const start = to - words.trimStart().length;
  return { from: start, to: start + words.trim().length };
}

/** The words of `paragraph`, in which what is no text is one character. */
export function textOf(paragraph: Node): string {
  return paragraph.textBetween(0, paragraph.content.size, undefined, "\ufffc");
}

/** `content` with the language of each paragraph on its words too. */
function withLanguages({ content }: Fragment): Fragment {
  return Fragment.from(
    content.map((node) => {
      if (node.isLeaf) {
        return node;
      }
      if (!node.isTextblock) {
        return node.copy(withLanguages(node.content));
      }
      return node.copy(
        Fragment.from(
          node.content.content.map((words) =>
            words.mark(
              languageOn(words, node)?.addToSet(words.marks) ?? words.marks,
            ),
          ),
        ),
      );
    }),
  );
}

/** What is copied, as its words may go into a paragraph of another language. */
export function copied({ content, openStart, openEnd }: Slice): Slice {
  return new Slice(withLanguages(content), openStart, openEnd);
}

/** Gives `mark` to what in the range `from` to `to` has no language itself. */
function markRest(tr: Transaction, { from, to }: Range, mark: Mark): void {
  tr.doc.nodesBetween(from, to, (words, at) => {
    if (words.isInline && languageMark(words.marks) === undefined) {
      tr.addMark(Math.max(from, at), Math.min(to, at + words.nodeSize), mark);
    }
  });
}

/** Has the words of the paragraph at `at` not state its own language again. */
function stateOnce(tr: Transaction, at: number): void {
  const paragraph = tr.doc.nodeAt(at);
  if (paragraph !== null && languageIn(statedBy(paragraph)) !== undefined) {
    tr.removeMark(
      at + 1,
      at + 1 + paragraph.content.size,
      markOf(statedBy(paragraph), tr.doc),
    );
  }
}

/**
 * The language that the words chosen state, the first of them that do, or
 * the paragraph of the cursor where none are chosen.
 */
export function languageAt({
  doc,
  selection: { empty, from, to, $from },
}: EditorState): string | undefined {
  if (empty) {
    return languageIn(statedBy($from.parent));
  }
  let language: Mark | undefined;
  doc.nodesBetween(from, to, (node, _at, holder) => {
    if (node.isInline && holder !== null) {
      language ??= languageOn(node, holder);
    }
  });
  return languageIn(language?.attrs["stated"] as Stated | undefined);
}

/**
 * Gives `language` to the words chosen, or to the paragraph of the cursor
 * where none are. A paragraph chosen whole has it itself, and words have
 * none of their own that are in the language of what stands around them,
 * which is `question` where that states none.
 */
export function chooseLanguage(language: string, question: string): Command {
  return ({ doc, selection, tr }, dispatch) => {
    const { language: type } = doc.type.schema.marks;
    const statedIn = (around: string) =>
      language === around ? {} : stating(language);
    for (const { $from, $to } of selection.ranges) {
      doc.nodesBetween($from.pos, $to.pos, (paragraph, at) => {
        if (!paragraph.isTextblock) {
          return true;
        }
        const start = at + 1;
        const { size } = paragraph.content;
        const from = Math.max(0, $from.pos - start);
        const to = Math.min(size, $to.pos - start);
        if (selection.empty || (from === 0 && to === size)) {
          tr.setNodeAttribute(at, "stated", statedIn(question));
          // With none chosen, words in yet another language keep that.
          if (!selection.empty) {
            tr.removeMark(start, start + size, type);
          }
          stateOnce(tr, at);
        } else if (from < to) {
          const words = trimmed(textOf(paragraph), { from, to });
          const stated = statedIn(languageIn(statedBy(paragraph)) ?? question);
          tr.removeMark(start + words.from, start + words.to, type);
          if (languageIn(stated) !== undefined) {
            tr.addMark(
              start + words.from,
              start + words.to,
              markOf(stated, doc),
            );
          }
        }
        return false;
      });
    }
    dispatch?.(tr);
    return true;
  };
}

/**
 * What words in Arabic letters are guessed to state: of the languages written
 * in them, Arabic alone is examined by a testing programme of `programmes/`.
 * The author corrects a wrong guess in the field that gives words a language.
 */
const ARABIC = stating("ar");

/** Whether `language` is written in Arabic letters. */
function isInArabicLetters(language: string): boolean {
  return /^Ara[bn]$/.test(localeOf(language)?.maximize().script ?? "");
}

/**
 * Whether the letters of `text` say that all of it is Arabic: it begins and
 * ends in such, and each other word begins with a capital, as names do.
 */
function isArabic(text: string): boolean {
  return (
    /^\P{L}*[\p{L}&&\p{scx=Arab}]/v.test(text) &&
    /[\p{L}&&\p{scx=Arab}]\P{L}*$/v.test(text) &&
    !/(?<!\p{L})\p{Ll}/u.test(text)
  );
}

/** Words in Arabic letters, with all but other letters among them. */
const ARABIC_WORDS = /\p{scx=Arab}(?:\P{L}*\p{scx=Arab})*/gu;

/** What is known of a change of a text. */
interface Change {
  /** The language of the question. */
  readonly question: string;
  /** The parts of the text that it put in or closed up. */
  readonly changed: readonly Range[];
  /** Where what stands at `at` now was, or what stood on the `side` of it. */
  readonly placeBefore: (at: number, side: -1 | 1) => number;
  /** Whether what stands at `at` now was typed or pasted. */
  readonly isNew: (at: number) => boolean;
  /** Whether the paragraph around `at` was in Arabic, as its letters said. */
  readonly wasGuessed: (at: number) => boolean;
}

/**
 * Guesses the language of the paragraph at `at`, or of its words that are in
 * Arabic letters and new, where the text around them is written in others. A
 * word that stood there in part without a language stays without one.
 */
function guess(tr: Transaction, at: number, change: Change): void {
  const { doc } = tr;
  const paragraph = doc.nodeAt(at);
  if (paragraph === null) {
    return;
  }
  const start = at + 1;
  const arabic = markOf(ARABIC, doc);
  const wasGuessed = change.wasGuessed(start);
  const own = wasGuessed ? undefined : languageIn(statedBy(paragraph));
  if (isInArabicLetters(own ?? change.question)) {
    return;
  }
  const markAt = (offset: number) =>
    languageMark(paragraph.nodeAt(offset)?.marks);
  const languageOf = (offset: number) =>
    markAt(offset) ??
    (wasGuessed || change.isNew(start + offset) ? arabic : undefined);
  const text = textOf(paragraph);
  if (
    own === undefined &&
    isArabic(text) &&
    [...text.matchAll(/[\p{L}&&\p{scx=Arab}]/gv)].every(({ index }) =>
      languageOf(index)?.eq(arabic),
    )
  ) {
    tr.setNodeAttribute(at, "stated", ARABIC);
    return;
  }
  if (wasGuessed) {
    tr.setNodeAttribute(at, "stated", {});
  }
  for (const { 0: words, index } of text.matchAll(ARABIC_WORDS)) {
    if (!/\p{L}/u.test(words)) {
      continue;
    }
    // The word before, whose language goes on in the one after it.
    let last: { readonly mark: Mark; readonly to: number } | undefined;
    for (const { 0: word, index: place } of words.matchAll(/\S+/g)) {
      const from = index + place;
      const offsets = Array.from(
        word.matchAll(/\p{scx=Arab}/gu),
        (character) => from + character.index,
      );
      const marks = offsets.map(markAt);
      const to = from + word.length;
      if (offsets.some((offset) => languageOf(offset) === undefined)) {
        last = undefined;
      } else if (offsets.length > 0) {
        const mark =
          marks.find((each) => each !== undefined) ?? last?.mark ?? arabic;
        if (marks.includes(undefined)) {
          markRest(
            tr,
            {
              from: start + (last?.mark.eq(mark) === true ? last.to : from),
              to: start + to,
            },
            mark,
          );
        }
        last = { mark, to };
      }
    }
  }
}

/** Letters that stand together, Arabic ones apart from others. */
const LETTERS = /[[\p{L}\p{M}]&&\p{scx=Arab}]+|[[\p{L}\p{M}]--\p{scx=Arab}]+/gv;

/**
 * Has new letters within a word of another language, or right beside it, be
 * in that language too, in the paragraph at `at`.
 */
function completeWords(tr: Transaction, at: number, { isNew }: Change): void {
  const paragraph = tr.doc.nodeAt(at);
  if (paragraph === null) {
    return;
  }
  for (const { 0: word, index } of textOf(paragraph).matchAll(LETTERS)) {
    const from = at + 1 + index;
    const letters = Array.from(word, (_, offset) => ({
      mark: languageMark(paragraph.nodeAt(index + offset)?.marks),
      isNew: isNew(from + offset),
    }));
    const mark = letters.find((letter) => letter.mark !== undefined)?.mark;
    if (
      mark !== undefined &&
      letters.every((letter) => letter.mark !== undefined || letter.isNew)
    ) {
      markRest(tr, { from, to: from + word.length }, mark);
    }
  }
}

/** The parts of a text that `transactions` put in or closed up. */
function changedBy(transactions: readonly Transaction[]): readonly Range[] {
  let changed: readonly Range[] = [];
  for (const map of transactions.flatMap(({ mapping }) => mapping.maps)) {
    const next = changed.map(({ from, to }) => ({
      from: map.map(from, -1),
      to: map.map(to, 1),
    }));
    map.forEach((_oldFrom, _oldTo, from, to) => {
      next.push({ from, to });
    });
    changed = next;
  }
  return changed;
}

/**
 * Has the words that `transactions` brought from a paragraph of `before`
 * into one of another language, as joining the two does, keep theirs.
 */
function keepLanguages(
  tr: Transaction,
  before: Node,
  transactions: readonly Transaction[],
  { question, changed, placeBefore, wasGuessed }: Change,
): void {
  const { doc } = tr;
  const placeNow = (at: number, side: -1 | 1) =>
    transactions.reduce((to, { mapping }) => mapping.map(to, side), at);
  const keep = (paragraph: Node, at: number) => {
    if (!paragraph.isTextblock) {
      return true;
    }
    const had = languageIn(statedBy(paragraph));
    const from = placeNow(at + 1, 1);
    const to = placeNow(at + 1 + paragraph.content.size, -1);
    if (from < to) {
      doc.nodesBetween(from, to, (holder, place) => {
        if (
          holder.isTextblock &&
          languageIn(statedBy(holder)) !== had &&
          !(had === undefined && wasGuessed(place + 1))
        ) {
          markRest(
            tr,
            {
              from: Math.max(from, place + 1),
              to: Math.min(to, place + 1 + holder.content.size),
            },
            markOf(
              had === undefined ? stating(question) : statedBy(paragraph),
              doc,
            ),
          );
        }
        return !holder.isTextblock;
      });
    }
    return false;
  };
  for (const { from, to } of changed) {
    before.nodesBetween(placeBefore(from, -1), placeBefore(to, 1), keep);
  }
}

/**
 * Follows the languages of a text of a question in the language `question`
 * as it is changed: words keep theirs, and new ones in Arabic letters give
 * it away.
 */
export function followLanguages(question: () => string): Plugin {
  return new Plugin({
    appendTransaction: (transactions, { doc: before }, { doc, tr }) => {
      const changed = changedBy(transactions);
      if (changed.length === 0 || transactions.some(isHistoryTransaction)) {
        return null;
      }
      const placeBefore = (at: number, side: -1 | 1) =>
        transactions.reduceRight(
          (to, { mapping }) => mapping.invert().map(to, side),
          at,
        );
      const change: Change = {
        question: question(),
        changed,
        placeBefore,
        isNew: (at) => changed.some(({ from, to }) => from <= at && at < to),
        wasGuessed: (at) => {
          const { parent } = before.resolve(placeBefore(at, 1));
          return (
            parent.isTextblock &&
            languageIn(statedBy(parent)) === languageIn(ARABIC) &&
            isArabic(textOf(parent))
          );
        },
      };
      keepLanguages(tr, before, transactions, change);
      const paragraphs = new Set<number>();
      for (const { from, to } of changed) {
        doc.nodesBetween(from, to, ({ isTextblock }, at) => {
          if (isTextblock) {
            paragraphs.add(at);
          }
          return !isTextblock;
        });
      }
      for (const at of paragraphs) {
        completeWords(tr, at, change);
        guess(tr, at, change);
        stateOnce(tr, at);
      }
      return tr.docChanged ? tr : null;
    },
  });
}
