/**
 * The places of a text: a gap, which stands in the place of its words, words
 * that are marked for the question, and words that have help. Each has an
 * `id`, by which what is asked for beneath the text names it.
 */
import { Fragment, type Mark, type Node } from "prosemirror-model";
import {
  AllSelection,
  type Command,
  type EditorState,
  NodeSelection,
  Plugin,
  type Selection,
  TextSelection,
} from "prosemirror-state";

import { drawnIdentifier } from "../answers/identifiers.ts";
import type { PlaceKind } from "../words.ts";
import {
  languageMark,
  languageOn,
  localeOf,
  textOf,
  trimmed,
} from "./language.ts";
import { readMarkup, TEXT_SCHEMA, writeMarkup } from "./markup.ts";

/** A place that was made. */
export interface MadePlace {
  readonly id: string;
  /** The markup of the words that stood or stand there, empty for none. */
  readonly words: string;
}

/** How the places of a text are named. */
export interface Naming {
  /** What each `id` begins with, which no other text of the question has. */
  readonly prefix: string;
  /** Each `id` that is taken, among them those of places that were deleted. */
  readonly taken: readonly string[];
}

/** A place, and where it stands. */
interface Standing {
  readonly id: string;
  readonly from: number;
  readonly to: number;
}

const { gap: GAP } = TEXT_SCHEMA.nodes;
const MARKS = TEXT_SCHEMA.marks;

/** What marks `node` as a place of `kind`, if anything does. */
function placeOn(node: Node, kind: PlaceKind): Node | Mark | undefined {
  return kind === "gap"
    ? node.type === GAP
      ? node
      : undefined
    : MARKS[kind].isInSet(node.marks);
}

/** The places of `kind` in `text`, in its order, each once for each run. */
export function placesIn(text: Node, kind: PlaceKind): readonly Standing[] {
  const places: Standing[] = [];
  text.descendants((node, at) => {
    const place = placeOn(node, kind);
    if (place === undefined) {
      return;
    }
    const id = place.attrs["id"] as string;
    const to = at + node.nodeSize;
    const last = places.at(-1);
    if (kind !== "gap" && last?.id === id && last.to === at) {
      places[places.length - 1] = { ...last, to };
    } else {
      places.push({ id, from: at, to });
    }
  });
  return places;
}

/**
 * An `id` drawn by chance that begins with `prefix` and as `kind` does, and
 * that nothing of `text` has.
 */
function freeId(
  text: Node,
  kind: PlaceKind,
  { prefix, taken }: Naming,
): string {
  const ids = [...taken];
  text.descendants(({ attrs, marks }) => {
    for (const each of [attrs, ...marks.map((mark) => mark.attrs)]) {
      ids.push(String(each["id"]));
    }
  });
  return drawnIdentifier(ids, `${prefix}${kind.charAt(0)}`);
}

/** What `state` has selected; of a whole text, from its first word to its last. */
function selectedIn({ selection }: EditorState): Selection {
  return selection instanceof AllSelection
    ? TextSelection.between(selection.$from, selection.$to)
    : selection;
}

/** The place of `kind` that `state` has selected or is written in. */
export function placeAt(
  state: EditorState,
  kind: PlaceKind,
): Standing | undefined {
  const { from, to } = selectedIn(state);
  return placesIn(state.doc, kind).find((place) =>
    from === to
      ? kind !== "gap" && place.from <= from && to <= place.to
      : place.from <= from && to <= place.to,
  );
}

/** What is made a place in `state`: what is selected, or the word around. */
function chosen(
  state: EditorState,
  language: string,
): { readonly from: number; readonly to: number } | undefined {
  const { $from, $to, empty, from, to } = selectedIn(state);
  if (!$from.sameParent($to) || !$from.parent.isTextblock) {
    return undefined;
  }
  const start = $from.start();
  const text = textOf($from.parent);
  if (empty) {
    const at = from - start;
    const words = new Intl.Segmenter(localeOf(language), {
      granularity: "word",
    });
    for (const { segment, index, isWordLike } of words.segment(text)) {
      if (isWordLike === true && index <= at && at <= index + segment.length) {
        return { from: start + index, to: start + index + segment.length };
      }
    }
    return { from, to };
  }
  const words = trimmed(text, { from: from - start, to: to - start });
  return { from: start + words.from, to: start + words.to };
}

/** The markup of the words from `from` to `to`, without the places in them. */
function wordsBetween(text: Node, from: number, to: number): string {
  const words: Node[] = [];
  const { word, help } = MARKS;
  const { parent: holder } = text.resolve(from);
  text.slice(from, to).content.descendants((node) => {
    if (node.isInline && node.type !== GAP) {
      const marks = word.removeFromSet(help.removeFromSet(node.marks));
      words.push(node.mark(languageOn(node, holder)?.addToSet(marks) ?? marks));
    }
  });
  const { paragraph, doc } = TEXT_SCHEMA.nodes;
  return writeMarkup(doc.create(null, paragraph.create(null, words))).replace(
    /^<p>(.*)<\/p>$/s,
    "$1",
  );
}

/**
 * Makes what is selected, or the word that is written in, a place of `kind`,
 * and tells `onMade`; it does nothing where there are no words to mark.
 */
export function makePlace(
  kind: PlaceKind,
  language: string,
  naming: Naming,
  onMade: (place: MadePlace) => void,
): Command {
  return (state, dispatch) => {
    const at = chosen(state, language);
    if (at === undefined || (kind !== "gap" && at.from >= at.to)) {
      return false;
    }
    const { from, to } = at;
    const words = wordsBetween(state.doc, from, to);
    const id = freeId(state.doc, kind, naming);
    const { tr } = state;
    if (kind === "gap") {
      // A sentence in another language runs on through its gap.
      const language = languageMark(
        from < to
          ? state.doc.nodeAt(from)?.marks
          : state.doc.resolve(from).marks(),
      );
      tr.replaceWith(
        from,
        to,
        GAP.create({ id }, null, language && [language]),
      );
      tr.setSelection(NodeSelection.create(tr.doc, from));
    } else {
      tr.removeMark(from, to, MARKS[kind]);
      tr.addMark(from, to, MARKS[kind].create({ id }));
    }
    dispatch?.(tr);
    onMade({ id, words });
    return true;
  };
}

/** Makes the place `id` of `kind` words again: those it has, or `words`. */
export function unmakePlace(
  kind: PlaceKind,
  id: string,
  words: string,
): Command {
  return ({ doc, tr }, dispatch) => {
    const before = readMarkup(TEXT_SCHEMA, `<p>${words}</p>`).firstChild;
    // From the last, since each changes where those after it stand.
    for (const { from, to } of placesIn(doc, kind)
      .filter((place) => place.id === id)
      .reverse()) {
      if (kind === "gap") {
        tr.replaceWith(from, to, before?.content ?? Fragment.empty);
      } else {
        tr.removeMark(from, to, MARKS[kind]);
      }
    }
    dispatch?.(tr);
    return true;
  };
}

/**
 * Lets no two places that a question asks about share an `id`, as those of a
 * paragraph split within marked words would: the first keeps it. A place in
 * two languages would be written as two, so its words have none of their own.
 */
export const PLACES_APART = new Plugin({
  appendTransaction: (transactions, _before, { doc, tr }) => {
    if (!transactions.some(({ docChanged }) => docChanged)) {
      return null;
    }
    for (const { from, to } of [
      ...placesIn(doc, "word"),
      ...placesIn(doc, "help"),
    ]) {
      const languages: (Mark | undefined)[] = [];
      doc.nodesBetween(from, to, ({ isInline, marks }) => {
        if (isInline) {
          languages.push(languageMark(marks));
        }
      });
      const [first] = languages;
      if (
        !languages.every((each) => (first && each?.eq(first)) ?? each === first)
      ) {
        tr.removeMark(from, to, MARKS.language);
      }
    }
    for (const kind of ["gap", "word"] as const) {
      const ids = new Set<string>();
      const again = placesIn(doc, kind).filter(({ id }) => {
        const isAgain = ids.has(id);
        ids.add(id);
        return isAgain;
      });
      for (const { from, to } of again.reverse()) {
        if (kind === "word") {
          tr.removeMark(from, to, MARKS.word);
        } else {
          tr.delete(from, to);
        }
      }
    }
    return tr.docChanged ? tr : null;
  },
});
