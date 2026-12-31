/**
 * The markup a text of a question may hold, as ProseMirror holds it, and
 * its reading and writing as the markup of QTI that the API takes. What the
 * schema has no place for can be neither typed, pasted, nor sent.
 */
import {
  type Attrs,
  DOMSerializer,
  type MarkSpec,
  DOMParser as MarkupParser,
  type Node,
  type NodeSpec,
  Schema,
  type TagParseRule,
} from "prosemirror-model";
import { tableNodes } from "prosemirror-tables";

import { drawnFormula } from "../formula/mathml.ts";
import {
  IN_LINES,
  markupIn,
  NAMED_BY,
  type PlaceKind,
  rootOf,
  XHTML,
} from "../words.ts";

/** The CSS weight from which a text of another program counts as bold. */
const BOLD_FROM = 600;

/** The attributes of a place in a text: its `id`, and what else it states. */
const PLACE_ATTRIBUTES = {
  id: { validate: "string" },
  /** The other attributes of its element, by their names. */
  others: { default: null },
};

/** The attributes of the element of the place of `kind` with `attrs`. */
function placeAttributes(
  kind: PlaceKind,
  attrs: Attrs,
): Record<string, string> {
  return {
    ...(attrs["others"] as Record<string, string> | null),
    [NAMED_BY[kind]]: attrs["id"] as string,
  };
}

/**
 * What states a language of its own in the markup, by the names of its
 * attributes: `xml:lang`, and `dir` where it is stated too. A paragraph may
 * state none.
 */
export type Stated = Readonly<Record<string, string>>;

/** Words in a language of their own. */
const LANGUAGE: MarkSpec = {
  attrs: { stated: {} },
  inclusive: false,
  toDOM: ({ attrs }) => ["span", attrs["stated"] as Stated, 0],
};

/** Words of a text that are a place of `kind`. */
const placed = (kind: "word" | "help"): MarkSpec => ({
  attrs: PLACE_ATTRIBUTES,
  inclusive: false,
  toDOM: ({ attrs }) => ["span", placeAttributes(kind, attrs), 0],
});

/** The element of underlined words, by the class that QTI has for them. */
const UNDERLINED = '[class="qti-underline"]';

/** The marks of a text; those of word processors are read from styles. */
const MARKS = {
  strong: {
    parseDOM: [
      { tag: "strong" },
      // Google Docs puts what it copies into a `b` that is not bold.
      {
        tag: "b",
        getAttrs: ({ style }) => style.fontWeight !== "normal" && null,
      },
      {
        style: "font-weight",
        getAttrs: (weight) =>
          (weight === "bold" || Number(weight) >= BOLD_FROM) && null,
      },
      {
        style: "font-weight=400",
        clearMark: ({ type }) => type.name === "strong",
      },
    ],
    toDOM: () => ["strong", 0],
  },
  em: {
    parseDOM: [
      { tag: "em" },
      { tag: "i" },
      { style: "font-style", getAttrs: (style) => style === "italic" && null },
      {
        style: "font-style",
        clearMark: ({ type }) => type.name === "em",
        getAttrs: (style) => style === "normal" && null,
      },
    ],
    toDOM: () => ["em", 0],
  },
  underline: {
    parseDOM: [
      { tag: `span${UNDERLINED}` },
      { tag: "u" },
      {
        style: "text-decoration-line",
        getAttrs: (line) => line.includes("underline") && null,
      },
    ],
    toDOM: () => ["span", { class: "qti-underline" }, 0],
  },
  sup: {
    excludes: "sup sub",
    parseDOM: [{ tag: "sup" }, { style: "vertical-align=super" }],
    toDOM: () => ["sup", 0],
  },
  sub: {
    excludes: "sup sub",
    parseDOM: [{ tag: "sub" }, { style: "vertical-align=sub" }],
    toDOM: () => ["sub", 0],
  },
} satisfies Record<string, MarkSpec>;

/** A paragraph, which may be in a language of its own. */
const PARAGRAPH: NodeSpec = {
  group: "block",
  content: "inline*",
  attrs: { stated: { default: {} } },
  parseDOM: [{ tag: "p" }],
  toDOM: ({ attrs }) => ["p", attrs["stated"] as Stated, 0],
};

/** Characters, which either kind of text holds. */
const TEXT: NodeSpec = { group: "inline" };

/** A formula, one piece of a line, in MathML. */
const FORMULA: NodeSpec = {
  group: "inline",
  inline: true,
  atom: true,
  attrs: { markup: { validate: "string" } },
  parseDOM: [
    {
      tag: "math",
      getAttrs: (math) => ({
        markup: new XMLSerializer().serializeToString(math),
      }),
    },
  ],
  toDOM: ({ attrs }) => drawnFormula(attrs["markup"] as string),
};

/**
 * A picture: its file, and what it shows. `null` is what is still to be
 * said, and an empty text that it only decorates.
 */
const PICTURE: NodeSpec = {
  group: "inline",
  inline: true,
  atom: true,
  draggable: true,
  attrs: {
    src: { validate: "string" },
    alt: { default: null, validate: "string|null" },
  },
  toDOM: ({ attrs }) => [
    "img",
    { src: attrs["src"] as string, alt: attrs["alt"] as string | null },
  ],
};

/** What a text holds and no button makes, or plays, whole as it is written. */
const WHOLE: NodeSpec = {
  atom: true,
  draggable: true,
  attrs: { markup: { validate: "string" } },
  toDOM: ({ attrs }) => {
    const [element] = rootOf(attrs["markup"] as string).children;
    // It is written among others of its namespace, which need not say so.
    element?.removeAttribute("xmlns");
    return document.importNode(element ?? document.createElement("p"), true);
  },
};

/** A gap of a text, which its question fills. */
const GAP: NodeSpec = {
  group: "inline",
  inline: true,
  atom: true,
  draggable: true,
  attrs: PLACE_ATTRIBUTES,
  toDOM: ({ attrs }) => ["span", placeAttributes("gap", attrs)],
};

/** What stands in a line and is kept as it is. */
const KEPT_WORDS: NodeSpec = { ...WHOLE, group: "inline", inline: true };

/** A text of paragraphs, lists, and tables. */
export const TEXT_SCHEMA = new Schema({
  nodes: {
    doc: { content: "(block | media)+" },
    paragraph: PARAGRAPH,
    bullet_list: {
      group: "block",
      content: "list_item+",
      parseDOM: [{ tag: "ul" }],
      toDOM: () => ["ul", 0],
    },
    ordered_list: {
      group: "block",
      content: "list_item+",
      parseDOM: [{ tag: "ol" }],
      toDOM: () => ["ol", 0],
    },
    list_item: {
      content: "paragraph block*",
      defining: true,
      parseDOM: [{ tag: "li" }],
      toDOM: () => ["li", 0],
    },
    ...tableNodes({
      tableGroup: "block",
      cellContent: "paragraph+",
      cellAttributes: {},
    }),
    hard_break: {
      group: "inline",
      inline: true,
      selectable: false,
      parseDOM: [{ tag: "br" }],
      toDOM: () => ["br"],
    },
    formula: FORMULA,
    picture: PICTURE,
    // A sound or a video, which plays between the blocks of a text alone.
    media: { ...WHOLE, group: "media" },
    kept_block: { ...WHOLE, group: "block" },
    kept_words: KEPT_WORDS,
    gap: GAP,
    text: TEXT,
  },
  // The first is the outermost, so that one place holds words of two styles,
  // and a sentence in another language runs on through a place.
  marks: {
    language: LANGUAGE,
    word: placed("word"),
    help: placed("help"),
    ...MARKS,
  },
});

/** A text of one line, such as an option: one paragraph, written as its words. */
export const LINE_SCHEMA = new Schema({
  nodes: {
    doc: { content: "paragraph" },
    paragraph: PARAGRAPH,
    formula: FORMULA,
    picture: PICTURE,
    kept_words: KEPT_WORDS,
    text: TEXT,
  },
  marks: { language: LANGUAGE, ...MARKS },
});

/** The attributes that state a language and its direction. */
const STATING = ["xml:lang", "dir"];

/**
 * The elements the editor writes, each with the attributes it may have; `b` and
 * `i` it reads, and writes as `strong` and `em`.
 */
const WRITTEN: Readonly<Record<string, readonly string[]>> = {
  p: STATING,
  span: STATING,
  strong: [],
  b: [],
  em: [],
  i: [],
  sup: [],
  sub: [],
  br: [],
  ul: [],
  ol: [],
  li: STATING,
  table: [],
  tbody: [],
  tr: [],
  th: ["colspan", "rowspan", ...STATING],
  td: ["colspan", "rowspan", ...STATING],
  img: ["src", "alt"],
};

/** The elements that hold blocks. */
const HOLDERS_OF_BLOCKS = "div, li, td, th";

/** The kind of node that holds `element`, which the editor does not write. */
function keptAs(element: Element): "media" | "kept_block" | "kept_words" {
  const { localName, parentElement: holder } = element;
  if (localName === "audio" || localName === "video") {
    return "media";
  }
  return holder?.matches(HOLDERS_OF_BLOCKS) === true &&
    !element.matches(IN_LINES)
    ? "kept_block"
    : "kept_words";
}

/**
 * The blocks that an element of the text can hold: of an item, those it
 * begins with. What holds another is kept whole, or that would leave it.
 */
const HELD_IN: Readonly<Record<string, string>> = {
  ul: "li",
  ol: "li",
  li: "p",
  table: "tbody, tr",
  tbody: "tr",
  tr: "th, td",
  th: "p",
  td: "p",
};

/**
 * Whether the editor writes `element` as it is, leaving its words aside, and
 * the schema has a place for each block that it holds.
 */
function isWritten(element: Element): boolean {
  const { localName, attributes, childNodes, parentElement } = element;
  const allowed = WRITTEN[localName];
  const held = HELD_IN[localName];
  const language = element.getAttribute("xml:lang");
  const isUnderlined = element.matches(`span${UNDERLINED}`);
  const content = [...childNodes].filter(
    (each) => !(each instanceof Text) || each.data.trim() !== "",
  );
  return (
    localName === "math" ||
    (allowed !== undefined &&
      [...attributes].every(
        ({ name }) =>
          name === "xmlns" ||
          allowed.includes(name) ||
          (name === "class" && isUnderlined),
      ) &&
      (language === null
        ? (localName !== "span" || isUnderlined) && !element.hasAttribute("dir")
        : // Within a place, or words of a language, it would part them.
          language !== "" &&
          !isUnderlined &&
          (localName !== "span" ||
            parentElement?.closest(`span:not(${UNDERLINED})`) === null)) &&
      (localName === "li" && language === null
        ? content.slice(0, 1)
        : content
      ).every(
        (each) =>
          held === undefined ||
          !(each instanceof Element) ||
          each.matches(IN_LINES) ||
          (each.matches(held) && language === null && isWritten(each)),
      ))
  );
}

/** The nodes that hold what no button makes, or plays. */
export const WHOLES = ["media", "kept_block", "kept_words"] as const;

/** Reads what the editor does not write as a node that keeps it. */
const KEEPING: readonly TagParseRule[] = WHOLES.map((node) => ({
  tag: "*",
  node,
  getAttrs: (element) =>
    !isWritten(element) &&
    keptAs(element) === node && {
      markup: new XMLSerializer().serializeToString(element),
    },
}));

/** Reads a picture whose file `isThere` finds, and leaves any other out. */
export const pictures = (
  isThere: (file: string) => boolean = () => true,
): TagParseRule => ({
  tag: "img",
  node: "picture",
  getAttrs: (picture) => {
    const src = picture.getAttribute("src") ?? "";
    return isThere(src) && { src, alt: picture.getAttribute("alt") };
  },
});

/** What the place of `kind` that `element` marks states. */
const readPlace =
  (kind: PlaceKind) =>
  (element: Element): Attrs => {
    const name = NAMED_BY[kind];
    const others = Object.fromEntries(
      [...element.attributes]
        .filter((each) => each.name !== name && each.name !== "xmlns")
        .map((each) => [each.name, each.value]),
    );
    return {
      id: element.getAttribute(name) ?? "",
      others: Object.keys(others).length === 0 ? null : others,
    };
  };

/** How each kind of place is read, where a text has places of it. */
export const PLACES: Readonly<Record<PlaceKind, TagParseRule>> = {
  gap: { tag: "span[id]:empty", node: "gap", getAttrs: readPlace("gap") },
  word: {
    tag: "span[id]:not(:empty)",
    mark: "word",
    getAttrs: readPlace("word"),
  },
  help: {
    tag: "span[data-catalog-idref]:not(:empty)",
    mark: "help",
    getAttrs: readPlace("help"),
  },
};

/** What `element` states of its language, `null` where it states none. */
function statedBy(element: Element): { readonly stated: Stated } | null {
  return element.hasAttribute("xml:lang")
    ? {
        stated: Object.fromEntries(
          [...element.attributes]
            .filter(({ name }) => STATING.includes(name))
            .map(({ name, value }) => [name, value]),
        ),
      }
    : null;
}

/** How a paragraph, and words within one, are read in their language. */
export const LANGUAGES: readonly TagParseRule[] = [
  { tag: "p", node: "paragraph", getAttrs: statedBy },
  {
    tag: "span",
    mark: "language",
    getAttrs: (span) => statedBy(span) ?? false,
  },
];

/** The elements that hold their text itself where it is one paragraph. */
const HOLDERS_OF_PARAGRAPHS = "li, td, th";

/**
 * What `holder` holds, such as one of {@link HOLDERS_OF_PARAGRAPHS}: where it
 * states a language, a paragraph that does.
 */
function contentOf(holder: HTMLElement): HTMLElement {
  const { stated } = statedBy(holder) ?? {};
  if (stated === undefined) {
    return holder;
  }
  const content = rootOf("<p/>") as HTMLElement;
  for (const [name, value] of Object.entries(stated)) {
    content.firstElementChild?.setAttribute(name, value);
  }
  content.firstElementChild?.append(...holder.childNodes);
  return content;
}

/**
 * The text that `markup` of the API or of a draft states, with the places of
 * each kind of `places`; what marks another is kept as it is.
 */
export function readMarkup(
  schema: Schema,
  markup: string,
  places: readonly PlaceKind[] = [],
): Node {
  const text = rootOf(markup);
  const [whole] = text.childNodes;
  // The words of a line that is wholly of a language are its paragraph's.
  const root =
    schema === LINE_SCHEMA &&
    text.childNodes.length === 1 &&
    whole instanceof HTMLElement &&
    whole.localName === "span" &&
    isWritten(whole)
      ? contentOf(whole)
      : text;
  return new MarkupParser(schema, [
    ...places.map((kind) => PLACES[kind]),
    ...KEEPING.filter(({ node = "" }) => schema.nodes[node] !== undefined),
    pictures(),
    ...LANGUAGES,
    ...MarkupParser.fromSchema(schema).rules.map((rule) =>
      rule.tag !== undefined &&
      HOLDERS_OF_PARAGRAPHS.split(", ").includes(rule.tag)
        ? { ...rule, contentElement: contentOf }
        : rule,
    ),
  ]).parse(root);
}

/** The attributes of a copied node of {@link WHOLES}: which, and its markup. */
export const HELD = { node: "data-held", markup: "data-markup" } as const;

/** What is copied of `node`, a whole: its markup beside what it holds. */
function copiedWhole({ type, attrs }: Node): HTMLElement {
  const markup = attrs["markup"] as string;
  const copy = document.createElement(type.isInline ? "span" : "div");
  copy.setAttribute(HELD.node, type.name);
  copy.setAttribute(HELD.markup, markup);
  copy.append(...document.importNode(rootOf(markup), true).childNodes);
  return copy;
}

/**
 * Writes what is copied from a text of `schema`: a gap with the words that
 * `wordsOf` gives it, which another text takes in its place, and so what is
 * kept.
 */
export function copying(
  schema: Schema,
  wordsOf: (id: string) => string,
): DOMSerializer {
  const nodes = DOMSerializer.nodesFromSchema(schema);
  return new DOMSerializer(
    {
      ...nodes,
      ...Object.fromEntries(
        WHOLES.filter((name) => schema.nodes[name] !== undefined).map(
          (name) => [name, copiedWhole],
        ),
      ),
      ...(schema.nodes["gap"] === undefined
        ? {}
        : {
            gap: ({ attrs }) => {
              const gap = document.createElement("span");
              for (const [name, value] of Object.entries(
                placeAttributes("gap", attrs),
              )) {
                gap.setAttribute(name, value);
              }
              const words = rootOf(wordsOf(attrs["id"] as string));
              gap.append(...document.importNode(words, true).childNodes);
              return gap;
            },
          }),
    },
    DOMSerializer.marksFromSchema(schema),
  );
}

/** `text` as the API takes it: empty when it holds nothing. */
export function writeMarkup(text: Node): string {
  const { schema } = text.type;
  const isLine = schema === LINE_SCHEMA;
  const written = document.implementation.createDocument(XHTML, "div");
  const root = written.documentElement;
  const { nodes, marks } = DOMSerializer.fromSchema(schema);
  // What is kept may hold paragraphs too, which stay as they came.
  const paragraphs: Element[] = [];
  new DOMSerializer(
    {
      ...nodes,
      paragraph: ({ attrs }) => {
        const paragraph = written.createElementNS(XHTML, isLine ? "span" : "p");
        for (const [name, value] of Object.entries(attrs["stated"] as Stated)) {
          paragraph.setAttribute(name, value);
        }
        paragraphs.push(paragraph);
        return { dom: paragraph, contentDOM: paragraph };
      },
    },
    marks,
  ).serializeFragment(text.content, { document: written }, root);
  for (const paragraph of paragraphs) {
    const { parentElement: holder, attributes, childNodes } = paragraph;
    const others = [...(holder?.children ?? [])].filter(
      (each) => each !== paragraph,
    );
    if (
      holder?.matches(HOLDERS_OF_PARAGRAPHS) === true &&
      others.length === 0
    ) {
      for (const { name, value } of [...attributes]) {
        holder.setAttribute(name, value);
        paragraph.removeAttribute(name);
      }
    }
    if (
      attributes.length === 0 &&
      (isLine ||
        (holder?.matches(HOLDERS_OF_PARAGRAPHS) === true &&
          others.every(({ localName }) => localName !== "p")))
    ) {
      paragraph.replaceWith(...childNodes);
    }
  }
  for (const last of [root.lastElementChild, root.firstElementChild]) {
    // The place to write after or before a table, left empty.
    if (
      last !== null &&
      paragraphs.includes(last) &&
      last.childNodes.length === 0
    ) {
      last.remove();
    }
  }
  return markupIn(root);
}
