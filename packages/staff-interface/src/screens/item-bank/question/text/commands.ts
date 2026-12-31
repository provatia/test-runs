/** What the buttons and the keys of a text do, and what of it is on. */
import { baseKeymap, toggleMark } from "prosemirror-commands";
import { history, redo, undo } from "prosemirror-history";
import { keymap } from "prosemirror-keymap";
import type { NodeType, Schema } from "prosemirror-model";
import {
  liftListItem,
  splitListItem,
  wrapInList,
} from "prosemirror-schema-list";
import {
  type Command,
  type EditorState,
  NodeSelection,
  Plugin,
  Selection,
  type SelectionBookmark,
  TextSelection,
  type Transaction,
} from "prosemirror-state";
import { isInTable, tableEditing } from "prosemirror-tables";

import { languageAt } from "./language.ts";
import { LINE_SCHEMA, TEXT_SCHEMA } from "./markup.ts";
import { PLACES_APART } from "./places.ts";

/** The styles of characters that a text may have. */
export type CharacterStyle = "strong" | "em" | "underline" | "sup" | "sub";

export type ListKind = "bullet_list" | "ordered_list";

/** What is on where the text is being written. */
export interface Writing {
  /** The language of the words chosen, or else the paragraph, if stated. */
  readonly language: string | undefined;
  /** Whether words are chosen. */
  readonly hasChosen: boolean;
  readonly styles: Readonly<Record<CharacterStyle, boolean>>;
  /** The kind of the innermost list, if it is in one. */
  readonly list: ListKind | undefined;
  readonly isInTable: boolean;
}

/** The rows and columns of a new table, its headers among them. */
const NEW_TABLE = { rows: 3, columns: 2 };

/** Puts `style` on the characters selected or typed next, or takes it off. */
export function toggleStyle(schema: Schema, style: CharacterStyle): Command {
  const type = schema.marks[style];
  return type === undefined ? () => false : toggleMark(type);
}

/** Whether `style` is on where `state` is being written. */
function isOn(state: EditorState, style: CharacterStyle): boolean {
  const type = state.schema.marks[style];
  if (type === undefined) {
    return false;
  }
  const { empty, from, to, $from } = state.selection;
  return empty
    ? type.isInSet(state.storedMarks ?? $from.marks()) !== undefined
    : state.doc.rangeHasMark(from, to, type);
}

/** The innermost list around the start of the selection, if any. */
function listAround({
  selection: { $from },
}: EditorState): { readonly type: NodeType; readonly at: number } | undefined {
  for (let { depth } = $from; depth > 0; depth -= 1) {
    const { type } = $from.node(depth);
    if (type.name === "bullet_list" || type.name === "ordered_list") {
      return { type, at: $from.before(depth) };
    }
  }
  return undefined;
}

/** What is on where `state` is being written. */
export function writingOf(state: EditorState): Writing {
  return {
    language: languageAt(state),
    hasChosen: !state.selection.empty,
    styles: {
      strong: isOn(state, "strong"),
      em: isOn(state, "em"),
      underline: isOn(state, "underline"),
      sup: isOn(state, "sup"),
      sub: isOn(state, "sub"),
    },
    list: listAround(state)?.type.name as ListKind | undefined,
    isInTable: isInTable(state),
  };
}

/**
 * Makes a list of `kind` of the paragraphs selected, gives the list they are
 * in that kind, or takes them out of it when it has the kind already.
 */
export function toggleList(kind: ListKind): Command {
  const { [kind]: type, list_item: item } = TEXT_SCHEMA.nodes;
  return (state, dispatch, view) => {
    const around = listAround(state);
    if (around === undefined) {
      return wrapInList(type)(state, dispatch, view);
    }
    if (around.type === type) {
      return liftListItem(item)(state, dispatch, view);
    }
    dispatch?.(state.tr.setNodeMarkup(around.at, type));
    return true;
  };
}

/** Inserts a table with a row of headers, and goes to its first cell. */
export const insertTable: Command = (state, dispatch) => {
  const {
    table,
    table_row: row,
    table_header: header,
    table_cell: cell,
  } = TEXT_SCHEMA.nodes;
  const rows = Array.from({ length: NEW_TABLE.rows }, (_, index) =>
    row.create(
      null,
      Array.from({ length: NEW_TABLE.columns }, () =>
        (index === 0 ? header : cell).createAndFill(),
      ).filter((each) => each !== null),
    ),
  );
  const inserted = table.create(null, rows);
  const { tr } = state;
  tr.replaceSelectionWith(inserted);
  tr.doc.descendants((node, at) => {
    if (node === inserted) {
      tr.setSelection(TextSelection.near(tr.doc.resolve(at + 1)));
    }
    return node.type !== table;
  });
  dispatch?.(tr.scrollIntoView());
  return true;
};

/**
 * Keeps an empty paragraph before a table that begins the text and after one
 * that ends it, where the cursor can go to write there.
 */
const PLACES_BESIDE_TABLES = new Plugin({
  appendTransaction: (_transactions, _before, { doc, tr }) => {
    const { paragraph, table } = TEXT_SCHEMA.nodes;
    if (doc.lastChild?.type === table) {
      tr.insert(doc.content.size, paragraph.create());
    }
    if (doc.firstChild?.type === table) {
      tr.insert(0, paragraph.create());
    }
    return tr.docChanged ? tr : null;
  },
});

/** The MathML of the formula that `state` has selected, if it has one. */
export function formulaSelected({
  selection,
}: EditorState): string | undefined {
  return selection instanceof NodeSelection &&
    selection.node.type.name === "formula"
    ? (selection.node.attrs["markup"] as string)
    : undefined;
}

/** Goes behind a formula that is selected, whose place typing would take. */
export const leaveFormula: Command = (state, dispatch) => {
  if (formulaSelected(state) === undefined) {
    return false;
  }
  dispatch?.(state.tr.setSelection(Selection.near(state.selection.$to)));
  return true;
};

/**
 * The change of `state` that puts the formula `markup` where `place` is, takes
 * out what stands there for an empty one, and leaves it for none. A selection
 * elsewhere stays, and one there goes behind the formula.
 */
export function formulaPut(
  state: EditorState,
  place: SelectionBookmark,
  markup: string | undefined,
): Transaction {
  const { doc, schema, selection, tr } = state;
  const { formula } = schema.nodes;
  const there = place.resolve(doc);
  tr.setSelection(there);
  if (markup === "") {
    tr.deleteSelection();
  } else if (markup !== undefined && formula !== undefined) {
    tr.replaceSelectionWith(formula.create({ markup }));
  }
  if (!selection.eq(there)) {
    tr.setSelection(selection.map(tr.doc, tr.mapping));
  } else if (tr.selection instanceof NodeSelection) {
    tr.setSelection(Selection.near(tr.selection.$to));
  }
  return tr;
}

/**
 * Puts the picture of the file `src` where the selection is, after a
 * paragraph that has words, which it would break.
 */
export function putPicture(src: string): Command {
  return ({ schema, selection: { $to }, tr }, dispatch) => {
    const { picture, paragraph } = schema.nodes;
    if (picture !== undefined && paragraph !== undefined) {
      const drawn = picture.create({ src });
      dispatch?.(
        schema === TEXT_SCHEMA && $to.depth === 1 && $to.parent.content.size > 0
          ? tr.insert($to.after(), paragraph.create(null, drawn))
          : tr.replaceSelectionWith(drawn),
      );
    }
    return true;
  };
}

/** Puts what `markup` plays between the blocks, after the selection's. */
export function putMedia(markup: string): Command {
  return ({ tr, selection: { $to } }, dispatch) => {
    dispatch?.(
      tr
        .insert(
          $to.depth === 0 ? $to.pos : $to.after(1),
          TEXT_SCHEMA.nodes.media.create({ markup }),
        )
        .scrollIntoView(),
    );
    return true;
  };
}

/** Says of the picture at `at` that it shows `alt`. */
export function describePicture(at: number, alt: string | null): Command {
  return ({ tr }, dispatch) => {
    dispatch?.(tr.setNodeAttribute(at, "alt", alt));
    return true;
  };
}

/** Breaks the line within a paragraph. */
const breakLine: Command = (state, dispatch) => {
  dispatch?.(
    state.tr
      .replaceSelectionWith(TEXT_SCHEMA.nodes.hard_break.create())
      .scrollIntoView(),
  );
  return true;
};

/** The keys that either kind of text has. */
function sharedKeys(schema: Schema): Plugin[] {
  return [
    history(),
    keymap({
      "Mod-z": undo,
      "Shift-Mod-z": redo,
      "Mod-y": redo,
      "Mod-b": toggleStyle(schema, "strong"),
      "Mod-i": toggleStyle(schema, "em"),
      "Mod-u": toggleStyle(schema, "underline"),
    }),
  ];
}

/** What a text of paragraphs does with keys and changes. */
export const TEXT_PLUGINS: readonly Plugin[] = [
  ...sharedKeys(TEXT_SCHEMA),
  keymap({
    Enter: splitListItem(TEXT_SCHEMA.nodes.list_item),
    "Shift-Enter": breakLine,
  }),
  keymap(baseKeymap),
  // It gives the cells selected together the class `selectedCell`.
  tableEditing(),
  PLACES_BESIDE_TABLES,
  PLACES_APART,
];

/** What a text of one line does with keys, of which Enter does nothing. */
export const LINE_PLUGINS: readonly Plugin[] = [
  ...sharedKeys(LINE_SCHEMA),
  keymap({ ...baseKeymap, Enter: () => true }),
];
