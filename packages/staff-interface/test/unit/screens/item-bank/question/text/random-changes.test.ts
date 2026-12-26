/** What a text keeps whatever is done to it, tried with changes at random. */
import {
  chainCommands,
  deleteSelection,
  joinBackward,
  splitBlock,
  toggleMark,
} from "prosemirror-commands";
import { history, redo, undo } from "prosemirror-history";
import type { Node, Slice } from "prosemirror-model";
import {
  type Command,
  EditorState,
  TextSelection,
  type Transaction,
} from "prosemirror-state";
import { expect, test } from "vitest";

import { toggleList } from "../../../../../../src/screens/item-bank/question/text/commands.ts";
import {
  chooseLanguage,
  copied,
  followLanguages,
} from "../../../../../../src/screens/item-bank/question/text/language.ts";
import {
  LINE_SCHEMA,
  readMarkup,
  TEXT_SCHEMA,
  writeMarkup,
} from "../../../../../../src/screens/item-bank/question/text/markup.ts";

/** What the texts and the lines begin as. */
const TEXTS = [
  "",
  "<p>buku</p>",
  '<p>كتاب</p><p xml:lang="en" dir="ltr">book here</p>',
  '<ul><li>satu</li><li xml:lang="ar" dir="rtl">كتاب</li></ul>',
  "<table><tbody><tr><td>satu</td><td>كتاب</td></tr></tbody></table>",
];
const LINES = ["", "كتاب", "buku كتاب"];

/** What is typed: letters, marks, and words of several scripts. */
const TYPED = [
  ...[
    "ا",
    "ك",
    "ت",
    "\u0650",
    "،",
    "؟",
    "پ",
    "a",
    "B",
    "ü",
    " ",
    ".",
    "1",
    "٢",
  ],
  ...["(", ")", "火"],
  "дом",
  "UIN",
  "كتاب",
  "قلم ",
  "dan ",
  "\u200F",
];

/** Numbers below 1 that `seed` alone decides. */
function numbersOf(seed: number): () => number {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1103515245) + 12345) >>> 0;
    return state / 2 ** 32;
  };
}

/** The letters of `doc`, each with its language, or else `language`. */
function lettersOf(doc: Node, language: string): readonly string[] {
  const letters: string[] = [];
  doc.descendants((node, _at, holder) => {
    const mark = node.marks.find(({ type }) => type.name === "language");
    const stated = (mark ?? holder)?.attrs["stated"] as
      Readonly<Record<string, string>> | undefined;
    for (const letter of node.text ?? "") {
      letters.push(`${letter} ${stated?.["xml:lang"] ?? language}`);
    }
  });
  return letters;
}

/**
 * Changes a text as `seed` decides, says in `done` what it does, and gives the
 * number of letters whose language it has compared.
 */
function changeAtRandom(seed: number, done: string[]): number {
  let compared = 0;
  const next = numbersOf(seed);
  const pick = <Value>(values: readonly Value[]): Value =>
    values[Math.floor(next() * values.length)] as Value;
  const isLine = next() < 0.25;
  const schema = isLine ? LINE_SCHEMA : TEXT_SCHEMA;
  const language = pick(["id", "en", "ar", "fa"]);
  const start = readMarkup(schema, pick(isLine ? LINES : TEXTS));
  done.push(`${language}: ${writeMarkup(start)}`);
  let state = EditorState.create({
    doc: start,
    plugins: [history({ newGroupDelay: 0 }), followLanguages(() => language)],
  });
  let held: Slice | undefined;
  const run = (command: Command) =>
    command(state, (transaction) => {
      state = state.apply(transaction);
    });
  /** Changes the text by `transaction`, which alone decides its letters. */
  const put = (transaction: Transaction) => {
    state = state.apply(transaction);
    expect(state.doc.textContent).toBe(transaction.doc.textContent);
  };
  const type = () => put(state.tr.insertText(pick(TYPED)));
  const changes: Readonly<Record<string, () => void>> = {
    type,
    "type more": type,
    delete: () => run(chainCommands(deleteSelection, joinBackward)),
    embolden: () => run(toggleMark(schema.marks.strong)),
    copy: () => {
      held = copied(state.selection.content());
    },
    paste: () => {
      if (held !== undefined) {
        put(state.tr.replaceSelection(held));
      }
    },
    choose: () => {
      const { textContent } = state.doc;
      run(chooseLanguage(pick(["id", "en", "fa", "ar"]), language));
      expect(state.doc.textContent).toBe(textContent);
    },
    ...(isLine
      ? {}
      : {
          split: () => run(splitBlock),
          list: () => run(toggleList("bullet_list")),
        }),
  };
  for (let turn = 0; turn < 14; turn += 1) {
    const { doc, tr } = state;
    const at = () => doc.resolve(Math.floor(next() * (doc.content.size + 1)));
    const anchor = at();
    const selection = TextSelection.between(
      anchor,
      next() < 0.5 ? anchor : at(),
    );
    state = state.apply(tr.setSelection(selection));
    const change = pick(Object.keys(changes));
    done.push(
      `${change} at ${String(selection.from)} to ${String(selection.to)}`,
    );
    changes[change]?.();
    state.doc.check();

    const before = lettersOf(doc, language);
    const after = lettersOf(state.doc, language);
    if (change !== "choose") {
      // Arabic is guessed anew, and what is no letter follows its neighbours.
      const stays = (letter: string) =>
        /^\p{L} (?:en|fa)$/u.test(letter) && !letter.endsWith(language);
      const ahead = doc.textBetween(0, selection.from).length;
      const behind = doc.textBetween(0, selection.to).length;
      const grown = after.length - before.length;
      const outside = [...before.entries()].filter(
        ([index, letter]) =>
          (index < ahead || index >= behind) && stays(letter),
      );
      compared += outside.length;
      expect(
        outside.map(([index]) => after[index < ahead ? index : index + grown]),
      ).toEqual(outside.map(([, letter]) => letter));
    }
    const again = readMarkup(schema, writeMarkup(state.doc));
    // A list that begins with another is read as a part kept whole.
    if (!String(again).includes("kept")) {
      const words = (letters: readonly string[]) =>
        letters.filter((letter) => /^\S/.test(letter));
      expect(words(lettersOf(again, language))).toEqual(words(after));
    }
  }
  const { doc: end } = state;
  while (undo(state, (transaction) => (state = state.apply(transaction))));
  expect(state.doc.toJSON()).toEqual(start.toJSON());
  while (redo(state, (transaction) => (state = state.apply(transaction))));
  expect(state.doc.toJSON()).toEqual(end.toJSON());
  return compared;
}

test("changes at random keep each letter and its language, are read back as they were written, and are undone and done again", () => {
  let compared = 0;
  for (let seed = 0; seed < 150; seed += 1) {
    const done: string[] = [];
    try {
      compared += changeAtRandom(seed, done);
    } catch (cause) {
      throw new Error(`seed ${String(seed)}, ${done.join("; ")}`, { cause });
    }
  }
  expect(compared).toBeGreaterThan(1000);
});
