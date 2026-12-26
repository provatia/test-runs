/**
 * A field for a text of a question: ProseMirror under the label, the
 * description, and the error that every field has, with buttons for its
 * markup. Its value is the markup the API takes.
 */
import { useStableCallback } from "../../../../stable-callback.ts";
import "./text-editor.css";
import { directionOf } from "@provatia/player-components/direction";
import { BOLD, ITALIC, SUBSCRIPT, SUPERSCRIPT } from "@provatia/tokens/icons";
import type { Node, Slice } from "prosemirror-model";
import { type Command, EditorState, Selection } from "prosemirror-state";
import {
  addColumnAfter,
  addRowAfter,
  deleteColumn,
  deleteRow,
  deleteTable,
  toggleHeaderRow,
} from "prosemirror-tables";
import { EditorView } from "prosemirror-view";
import {
  type ReactNode,
  type Ref,
  Suspense,
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { RefusalNotice } from "../../../../api/refusal.tsx";
import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import { Icon } from "../../../../components/icon.tsx";
import { Button, Notice, Popover } from "../../../../components/index.ts";
import { useLanguage, useStrings } from "../../../../locales/localization.tsx";
import { textEditorStrings } from "../../../../locales/part-strings.ts";
import { Parts } from "../../../../navigation/parts.tsx";
import { useAddressOf, useStoring } from "../files.tsx";
import { FormulaEditor } from "../formula/index.ts";
import { type PlaceKind, XHTML } from "../words.ts";
import {
  type CharacterStyle,
  describePicture,
  formulaSelected,
  insertTable,
  LINE_PLUGINS,
  putFormula,
  putMedia,
  putPicture,
  TEXT_PLUGINS,
  toggleList,
  toggleStyle,
  type Writing,
  writingOf,
} from "./commands.ts";
import { chooseLanguage, copied, followLanguages } from "./language.ts";
import { LanguageOfWords } from "./language-of-words.tsx";
import {
  copying,
  LINE_SCHEMA,
  readMarkup,
  TEXT_SCHEMA,
  writeMarkup,
} from "./markup.ts";
import { bringsAnything, type LeftOut, PastedParser } from "./pasted.ts";
import {
  arePictures,
  Descriptions,
  type Picture,
  picturesOf,
} from "./pictures.tsx";
import {
  type MadePlace,
  makePlace,
  type Naming,
  placeAt,
  placesIn,
  unmakePlace,
} from "./places.ts";
import { Toolbar } from "./toolbar.tsx";
import { drawFiles, drawGaps, viewsIn, wordsIn } from "./views.ts";

/** The places of a kind that a text marks. */
export interface TextPlaces extends Naming {
  readonly kind: PlaceKind;
  /** What the button says that makes one, that of help behind "Insert". */
  readonly label: string;
  /** The markup that stands in the place of a gap. */
  readonly wordsOf?: (id: string) => string;
  /** Takes one that was made. */
  readonly onMade: (place: MadePlace) => void;
  /** Gives the focus to what asks about the place `id`, made or there. */
  readonly onShow: (id: string) => void;
}

/** What is done with the places of a text from outside of it. */
export interface PlacesHandle {
  /** Makes the place `id` of `kind` words again. */
  readonly unmake: (kind: PlaceKind, id: string) => void;
}

/** The properties of a text editor. */
export interface TextEditorProps {
  /** The label, the field's accessible name. */
  readonly label: string;
  /** What the text is for, shown under it. */
  readonly description?: string;
  /** Why the text is refused; it is shown invalid while it is given. */
  readonly errorMessage?: string;
  /** The markup of the text, empty for none. */
  readonly value: string;
  /** What a change of the text does. */
  readonly onChange: (value: string) => void;
  /** The language of the text, a BCP 47 tag, which gives its direction. */
  readonly language: string;
  /**
   * Whether the text has one line, as an option has: it holds no lists and
   * no tables, and its markup is made behind "More".
   */
  readonly isLine?: boolean;
  /** Whether the label is announced and not shown, as beside its choice. */
  readonly isLabelHidden?: boolean;
  /** Whether the text takes pictures. */
  readonly takesPictures?: boolean;
  /** Whether the text takes sounds and videos. */
  readonly takesMedia?: boolean;
  /** Whether a picture that is not described is refused. */
  readonly isChecked?: boolean;
  /** The places it marks, of one kind or of several. */
  readonly places?: readonly TextPlaces[];
  /** What is done with its places from outside of it. */
  readonly placesRef?: Ref<PlacesHandle>;
  /**
   * What else is done with a text of one line, behind "More", which is named
   * `name`.
   */
  readonly more?: { readonly name: string; readonly children: ReactNode };
}

/** A text without places. */
const NO_PLACES: readonly TextPlaces[] = [];

/** The files a text takes, by the button that inserts one. */
const FILE_TYPES = {
  picture: "image/png,image/jpeg",
  sound: ".mp3,.m4a,.wav,audio/mpeg,audio/mp4,audio/wav",
  video: ".mp4,video/mp4",
} as const;

/** The markup of the `element` that plays the file `src`. */
function mediaMarkup(element: "audio" | "video", src: string): string {
  const media = document.implementation.createDocument(
    XHTML,
    element,
  ).documentElement;
  media.setAttribute("src", src);
  return new XMLSerializer().serializeToString(media);
}

/** Whether `text` has the video of the markup `whole`, which it has once. */
function hasVideo(text: Node, whole: string): boolean {
  let is = false;
  text.descendants(({ attrs }) => {
    is ||= whole.startsWith("<video") && attrs["markup"] === whole;
  });
  return is;
}

/** The styles that have a button, each with the icon the button shows. */
const STYLES: readonly (readonly [CharacterStyle, string])[] = [
  ["strong", BOLD],
  ["em", ITALIC],
  ["sup", SUPERSCRIPT],
  ["sub", SUBSCRIPT],
];

/** The kinds of place. */
const PLACE_KINDS: readonly PlaceKind[] = ["gap", "word", "help"];

/** The kinds of place that `kinds` names, with a space between two. */
function placeKindsIn(kinds: string): readonly PlaceKind[] {
  return PLACE_KINDS.filter((kind) => kinds.split(" ").includes(kind));
}

/** Whether two states of writing show the same buttons. */
function isSame(one: Writing, other: Writing): boolean {
  return (
    one.language === other.language &&
    one.hasChosen === other.hasChosen &&
    one.list === other.list &&
    one.isInTable === other.isInTable &&
    STYLES.every(([style]) => one.styles[style] === other.styles[style])
  );
}

/** A field for a text of a question. */
export function TextEditor({
  label,
  description,
  errorMessage,
  value,
  onChange,
  language,
  isLine = false,
  isLabelHidden = false,
  takesPictures = true,
  takesMedia = false,
  isChecked = false,
  places = NO_PLACES,
  placesRef,
  more,
}: TextEditorProps): ReactNode {
  const words = textEditorStrings.useStrings();
  const shown = useLanguage();
  const { more: moreLabel } = useStrings();
  const ids = useFieldIds();
  const labelId = `${ids.control}-label`;
  const schema = isLine ? LINE_SCHEMA : TEXT_SCHEMA;
  const place = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView>(null);
  // The markup the editor holds, which another value given replaces.
  const held = useRef("");
  const read = useRef("");
  const [writing, setWriting] = useState<Writing>();
  const [leftOut, setLeftOut] = useState<readonly LeftOut[]>([]);
  // The formula being written, which is new where it has no markup yet.
  const [formula, setFormula] = useState<{ readonly markup?: string }>();
  const [pictures, setPictures] = useState<readonly Picture[]>([]);
  const addressOf = useAddressOf();
  const storing = useStoring();
  const chooser = useRef<HTMLInputElement>(null);
  const chosenKind = useRef<keyof typeof FILE_TYPES>("picture");
  // The picture just inserted, whose description is asked for next.
  const inserted = useRef<number>(undefined);
  const field = useRef<HTMLDivElement>(null);
  const change = useStableCallback(onChange);
  const files = useRef(addressOf);
  const asked = useRef(language);
  const wordsOf = (id: string) =>
    places.find(({ kind }) => kind === "gap")?.wordsOf?.(id) ?? "";
  const gapWords = useRef(wordsOf);
  // The kinds alone say how the markup is read.
  const kinds = places.map(({ kind }) => kind).join(" ");
  // The places the text has or had, each by its kind and its `id`, and its
  // pictures and what it keeps, by the file and the markup.
  const had = useRef(new Set<string>());
  const [isUnmarked, setIsUnmarked] = useState(false);

  /** Shows what `text` holds below its words, and remembers its places. */
  const follow = useCallback((text: Node) => {
    const now = picturesOf(text);
    setPictures((before) => (arePictures(before, now) ? before : now));
    text.descendants(({ attrs }) => {
      const whole = (attrs["src"] ?? attrs["markup"]) as string | undefined;
      if (whole !== undefined) {
        had.current.add(whole);
      }
    });
    for (const kind of placeKindsIn(read.current)) {
      for (const { id } of placesIn(text, kind)) {
        had.current.add(`${kind} ${id}`);
      }
    }
  }, []);

  useLayoutEffect(() => {
    /**
     * Passes over a `slice` that brings nothing, and says so of a picture
     * among the files of `held`.
     */
    const passOver = (slice: Slice, held: DataTransfer | null) => {
      if (bringsAnything(slice)) {
        return false;
      }
      const files = [...(held?.files ?? [])];
      if (files.some(({ type }) => type.startsWith("image/"))) {
        setLeftOut(["picture"]);
      }
      return true;
    };
    const view: EditorView = new EditorView(place.current, {
      state: EditorState.create({
        schema,
        plugins: [
          ...(isLine ? LINE_PLUGINS : TEXT_PLUGINS),
          followLanguages(() => asked.current),
        ],
      }),
      clipboardParser: new PastedParser(schema, setLeftOut, {
        kinds: () => placeKindsIn(read.current),
        held: (whole) =>
          had.current.has(whole) && !hasVideo(view.state.doc, whole),
        returns: (kind, id) =>
          had.current.has(`${kind} ${id}`) &&
          (kind === "help" ||
            !placesIn(view.state.doc, kind).some((there) => there.id === id)),
      }),
      clipboardSerializer: copying(schema, (id) => gapWords.current(id)),
      transformCopied: copied,
      markViews: wordsIn(shown),
      nodeViews: viewsIn(
        words,
        shown,
        (source) => files.current(source),
        (id) => gapWords.current(id),
      ),
      handlePaste: (_view, { clipboardData }, slice) =>
        passOver(slice, clipboardData),
      handleDrop: (_view, { dataTransfer }, slice) =>
        passOver(slice, dataTransfer),
      // ProseMirror would keep the key from a menu or a dialog over the text.
      handleDOMEvents: { keydown: (_view, { key }) => key === "Escape" },
      handleKeyDown: ({ state }, { key }) => {
        const markup = formulaSelected(state);
        if (key !== "Enter" || markup === undefined) {
          return false;
        }
        setFormula({ markup });
        return true;
      },
      handleClickOn: (_view, _position, { type, attrs }) => {
        if (type.name === "formula") {
          setFormula({ markup: attrs["markup"] as string });
        }
        // The press selects it as well, which its change replaces.
        return false;
      },
      dispatchTransaction: (transaction) => {
        view.updateState(view.state.apply(transaction));
        setIsUnmarked(false);
        const now = writingOf(view.state);
        setWriting((before) =>
          before !== undefined && isSame(before, now) ? before : now,
        );
        if (transaction.docChanged) {
          follow(view.state.doc);
          held.current = writeMarkup(view.state.doc);
          change(held.current);
        }
      },
    });
    editor.current = view;
    held.current = "";
    read.current = "";
    return () => {
      view.destroy();
      editor.current = null;
    };
  }, [schema, isLine, change, words, shown, follow]);

  useLayoutEffect(() => {
    const view = editor.current;
    if (view !== null && (value !== held.current || kinds !== read.current)) {
      held.current = value;
      read.current = kinds;
      const doc = readMarkup(schema, value, placeKindsIn(kinds));
      view.updateState(
        EditorState.create({
          doc,
          // What is typed first would take the place of a selected piece.
          selection:
            Selection.findFrom(doc.resolve(0), 1, true) ??
            Selection.atStart(doc),
          plugins: view.state.plugins,
        }),
      );
      follow(view.state.doc);
      setWriting(writingOf(view.state));
    }
  }, [schema, isLine, change, words, follow, value, kinds]);

  const describing = describedBy(ids, description, errorMessage);
  const isRefused = errorMessage !== undefined;
  useLayoutEffect(() => {
    editor.current?.setProps({
      attributes: {
        id: ids.control,
        class: "provatia-field-control",
        role: "textbox",
        "aria-multiline": String(!isLine),
        "aria-labelledby": labelId,
        lang: language,
        dir: directionOf(language),
        ...(describing === undefined ? {} : { "aria-describedby": describing }),
        ...(isRefused ? { "aria-invalid": "true" } : {}),
      },
    });
  }, [
    schema,
    isLine,
    change,
    words,
    follow,
    ids.control,
    labelId,
    language,
    describing,
    isRefused,
  ]);

  useLayoutEffect(() => {
    asked.current = language;
  }, [language]);
  useLayoutEffect(() => {
    files.current = addressOf;
    if (editor.current !== null) {
      drawFiles(editor.current.dom, addressOf);
    }
  }, [addressOf]);
  useLayoutEffect(() => {
    gapWords.current = wordsOf;
    if (editor.current !== null) {
      drawGaps(editor.current.dom, wordsOf, addressOf);
    }
  });
  useLayoutEffect(() => {
    if (inserted.current !== undefined) {
      const place = inserted.current;
      inserted.current = undefined;
      const described = field.current?.querySelectorAll(
        ".staff-text-description",
      )[place];
      described?.querySelector("input")?.focus();
    }
  });

  /** Carries `command` out, and goes on in the text. */
  const run = (command: Command) => () => {
    const view = editor.current;
    if (view !== null) {
      command(view.state, view.dispatch);
      view.focus();
    }
  };
  const unmake = (kind: PlaceKind, id: string) => {
    run(unmakePlace(kind, id, wordsOf(id)))();
  };
  useImperativeHandle(placesRef, () => ({ unmake }));
  /** Makes a place of what is chosen, or leads to the one that is. */
  const mark =
    ({ kind, onMade, onShow, ...naming }: TextPlaces) =>
    () => {
      const view = editor.current;
      if (view === null) {
        return;
      }
      const there = placeAt(view.state, kind);
      if (there !== undefined) {
        onShow(there.id);
        return;
      }
      const isMade = makePlace(kind, language, naming, (place) => {
        onMade(place);
        onShow(place.id);
      })(view.state, view.dispatch);
      if (!isMade) {
        view.focus();
        setIsUnmarked(true);
      }
    };
  /** Asks for a file of the kind `kind`. */
  const choose = (kind: keyof typeof FILE_TYPES) => () => {
    if (chooser.current !== null) {
      chosenKind.current = kind;
      chooser.current.accept = FILE_TYPES[kind];
      chooser.current.click();
    }
  };
  /** Puts the file `source` in; `isAwaited`, the focus goes to it. */
  const insertFile = (
    kind: keyof typeof FILE_TYPES,
    source: string,
    isAwaited: boolean,
  ) => {
    const view = editor.current;
    if (view === null) {
      return;
    }
    if (kind !== "picture") {
      const element = kind === "sound" ? "audio" : "video";
      putMedia(mediaMarkup(element, source))(view.state, view.dispatch);
      if (isAwaited) {
        view.focus();
      }
    } else {
      putPicture(source)(view.state, (transaction) => {
        if (isAwaited) {
          const others = picturesOf(transaction.before).map(({ at }) =>
            transaction.mapping.map(at),
          );
          inserted.current = picturesOf(transaction.doc).findIndex(
            ({ at }) => !others.includes(at),
          );
        }
        view.dispatch(transaction);
      });
    }
  };
  const styles = STYLES.map(([style, icon]) => (
    <Button
      key={style}
      label={words.styles[style]}
      isPressed={writing?.styles[style] ?? false}
      onPress={run(toggleStyle(schema, style))}
    >
      <Icon path={icon} />
    </Button>
  ));
  const insertions = (
    <>
      {takesPictures ? (
        <Button variant="text" onPress={choose("picture")}>
          {words.picture}
        </Button>
      ) : null}
      {takesMedia ? (
        <>
          <Button variant="text" onPress={choose("sound")}>
            {words.sound}
          </Button>
          <Button variant="text" onPress={choose("video")}>
            {words.video}
          </Button>
        </>
      ) : null}
      <Button variant="text" onPress={() => setFormula({})}>
        {words.formula}
      </Button>
    </>
  );
  const languageOfWords = (
    <LanguageOfWords
      writing={writing}
      question={language}
      onChoose={(chosen) => {
        const view = editor.current;
        if (view !== null) {
          chooseLanguage(chosen, language)(view.state, view.dispatch);
        }
      }}
    />
  );
  const [helped, marking] = [true, false].map((isHelp) =>
    places
      .filter(({ kind }) => (kind === "help") === isHelp)
      .map((each) => (
        <Button
          key={each.kind}
          {...(isHelp ? { variant: "text" } : {})}
          onPress={mark(each)}
        >
          {each.label}
        </Button>
      )),
  );
  return (
    <div ref={field} className="provatia-field">
      <span
        id={labelId}
        className={
          isLabelHidden ? "provatia-visually-hidden" : "provatia-field-label"
        }
        onClick={() => editor.current?.focus()}
      >
        {label}
      </span>
      <div className="staff-text-row">
        <div className="staff-text provatia-text-frame" data-line={isLine}>
          {isLine ? null : (
            <Toolbar
              label={words.toolbar(label)}
              textId={ids.control}
              {...(marking?.length === 0 ? {} : { first: STYLES.length })}
            >
              {styles}
              {marking}
              <Popover look="text" label={words.insert}>
                {insertions}
                {helped}
                <Button
                  variant="text"
                  isPressed={writing?.list === "bullet_list"}
                  onPress={run(toggleList("bullet_list"))}
                >
                  {words.bulletedList}
                </Button>
                <Button
                  variant="text"
                  isPressed={writing?.list === "ordered_list"}
                  onPress={run(toggleList("ordered_list"))}
                >
                  {words.numberedList}
                </Button>
                {writing?.isInTable === true ? (
                  <>
                    <Button variant="text" onPress={run(addRowAfter)}>
                      {words.addRow}
                    </Button>
                    <Button variant="text" onPress={run(addColumnAfter)}>
                      {words.addColumn}
                    </Button>
                    <Button variant="text" onPress={run(deleteRow)}>
                      {words.deleteRow}
                    </Button>
                    <Button variant="text" onPress={run(deleteColumn)}>
                      {words.deleteColumn}
                    </Button>
                    <Button variant="text" onPress={run(toggleHeaderRow)}>
                      {words.toggleHeaders}
                    </Button>
                    <Button variant="text" onPress={run(deleteTable)}>
                      {words.deleteTable}
                    </Button>
                  </>
                ) : (
                  <Button variant="text" onPress={run(insertTable)}>
                    {words.table}
                  </Button>
                )}
                {languageOfWords}
              </Popover>
            </Toolbar>
          )}
          <div ref={place} />
          {pictures.length === 0 ? null : (
            <Descriptions
              pictures={pictures}
              language={language}
              isChecked={isChecked}
              onDescribe={({ at }, alt) => {
                const view = editor.current;
                if (view !== null) {
                  describePicture(at, alt)(view.state, view.dispatch);
                }
              }}
            />
          )}
          {formula === undefined ? null : (
            <Parts>
              {/* The text stays in its place while the formula editor loads. */}
              <Suspense fallback={null}>
                <FormulaEditor
                  markup={formula.markup}
                  onDone={(markup) => {
                    setFormula(undefined);
                    run(putFormula(markup))();
                  }}
                  onCancel={() => {
                    setFormula(undefined);
                    editor.current?.focus();
                  }}
                />
              </Suspense>
            </Parts>
          )}
        </div>
        {isLine ? (
          <Popover
            look="text"
            label={moreLabel}
            {...(more === undefined ? {} : { name: more.name })}
          >
            <div className="staff-text-styles">{styles}</div>
            {insertions}
            {languageOfWords}
            {more?.children}
          </Popover>
        ) : null}
      </div>
      <input
        ref={chooser}
        type="file"
        hidden
        onChange={({ target }) => {
          const file = target.files?.item(0);
          if (file != null) {
            // The operation shows a refusal, and never rejects.
            const kind = chosenKind.current;
            const { activeElement: chosenAt } = document;
            void storing.store(file, (source) => {
              // Whoever writes elsewhere by now goes on there.
              const { activeElement: at, body } = document;
              insertFile(kind, source, at === chosenAt || at === body);
            });
          }
          // The same file, corrected and chosen again, is a change too.
          target.value = "";
        }}
      />
      {storing.isPending ? <Notice>{words.storing}</Notice> : null}
      <RefusalNotice
        refusal={storing.refusal}
        rules={{ "/file": words.fileRule }}
        isAlone
      />
      <span role="status" className="provatia-field-description">
        {isUnmarked
          ? words.unmarked
          : leftOut.map((each) => words.leftOut[each]).join(" ")}
      </span>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
