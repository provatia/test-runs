/**
 * The editing of a written answer kept in its box: the controls Cut, Copy,
 * Paste, Undo, and Redo of an extended text interaction whose
 * `data-clipboard` is `interaction` (`conformance/interpretations.md`
 * INT-098), its keys, and the refusal of text from outside the box. It
 * loads with the first such interaction.
 */
import { html, type ReactiveControllerHost } from "lit";

import { LoadedWords } from "../locales/loaded-words.js";
import type { Locale } from "../locales/locale.js";

/**
 * The pause that ends a run of typing or of deletion, which Undo takes back
 * at once: the one after which what is typed is given to the attempt
 * controller (`specs/player/rendering` "What is typed is given once for a
 * pause").
 */
const RUN_PAUSE_MILLISECONDS = 1000;

/**
 * The changes Undo keeps. Chosen: each keeps the whole text of its field, so
 * 100 of an essay of 2,000 characters keep 200,000.
 */
const MAX_UNDO_STEPS = 100;

/** What a change of a field takes back. */
interface Snapshot {
  /** The field's place among the interaction's fields. */
  readonly index: number;
  readonly value: string;
  readonly start: number;
  readonly end: number;
}

/** An edit a control or its key makes. */
type Edit = "cut" | "copy" | "paste" | "undo" | "redo";

/** The keys of each edit, as `aria-keyshortcuts` writes them. */
const KEYS: Readonly<Record<Edit, string>> = {
  cut: "Control+X Meta+X",
  copy: "Control+C Meta+C",
  paste: "Control+V Meta+V",
  undo: "Control+Z Meta+Z",
  redo: "Control+Y Meta+Y Control+Shift+Z Meta+Shift+Z",
};

/** The edit of each letter pressed with Control or Command. */
const EDIT_OF_KEY: Readonly<Record<string, Edit>> = {
  x: "cut",
  c: "copy",
  v: "paste",
  z: "undo",
  y: "redo",
};

/** The kinds of input that bring text from outside the box. */
const FROM_OUTSIDE = new Set([
  "insertFromDrop",
  "insertFromPaste",
  "insertFromPasteAsQuotation",
  "insertFromYank",
]);

/** The field `event` happened in, if it happened in one. */
function fieldOf(event: Event): HTMLTextAreaElement | undefined {
  const target = event.composedPath()[0];
  return target instanceof HTMLTextAreaElement ? target : undefined;
}

/** The text and selection of `field`, the one at `index`. */
function snapshotOf(field: HTMLTextAreaElement, index: number): Snapshot {
  return {
    index,
    value: field.value,
    start: field.selectionStart,
    end: field.selectionEnd,
  };
}

/** The component whose fields the editing serves. */
interface EditedHost extends ReactiveControllerHost, HTMLElement {
  readonly renderRoot: HTMLElement | DocumentFragment;
  readonly locale: Locale;
  /** Whether the fields take no input, as while the attempt is suspended. */
  readonly readOnly: boolean;
}

/**
 * The editing of the fields of `host`: one clipboard and one history of
 * changes for all of them, which the controls apply to the field the
 * candidate was last in. A change it makes reaches the component as an
 * `input` event of its field, as typing does.
 */
export class WrittenAnswerEditing {
  readonly #host: EditedHost;
  /** The text last cut or copied in the box, if any. */
  #clipboard = "";
  #undo: Snapshot[] = [];
  #redo: Snapshot[] = [];
  /** The run of typing or deletion that the next such change continues. */
  #run: { kind: string; index: number; at: number } | undefined;
  /** The field the candidate was last in. */
  #field: HTMLTextAreaElement | undefined;
  /** Whether that field had text selected as the candidate left it. */
  #hasSelection = false;
  /** What the status region says last. */
  #status = "";
  readonly #words: LoadedWords<"editing">;

  constructor(host: EditedHost) {
    this.#host = host;
    this.#words = new LoadedWords(host, "editing", {
      en: async () =>
        (await import("../locales/editing-english.js")).ENGLISH_EDITING,
      id: async () =>
        (await import("../locales/editing-indonesian.js")).INDONESIAN_EDITING,
    });
    const root = host.renderRoot;
    root.addEventListener("keydown", (event) => {
      this.#pressed(event as KeyboardEvent);
    });
    root.addEventListener("beforeinput", (event) => {
      this.#changing(event as InputEvent);
    });
    for (const type of ["copy", "cut"] as const) {
      root.addEventListener(type, (event) => {
        // The copy is kept in the box, and the system's clipboard keeps
        // what it held: a cancelled copy writes no item to it.
        event.preventDefault();
        this.#edit(type, fieldOf(event));
      });
    }
    for (const type of ["paste", "drop"]) {
      root.addEventListener(type, (event) => {
        event.preventDefault();
        this.#say(this.#words.locale()?.strings.editing.outside ?? "");
      });
    }
    root.addEventListener("dragstart", (event) => {
      event.preventDefault();
    });
    root.addEventListener("focusin", (event) => {
      this.#field = fieldOf(event) ?? this.#field;
    });
    // A selection changes by the keys, the pointer, or touch, which each
    // browser tells by some of these events, and stays as the candidate
    // moves to a control.
    for (const type of [
      "select",
      "selectionchange",
      "keyup",
      "pointerup",
      "focusout",
    ]) {
      root.addEventListener(type, (event) => {
        const field = fieldOf(event);
        const hasSelection =
          field !== undefined && field.selectionStart !== field.selectionEnd;
        if (field !== undefined && hasSelection !== this.#hasSelection) {
          this.#hasSelection = hasSelection;
          host.requestUpdate();
        }
      });
    }
  }

  /**
   * The editing of the fields of `host`, once the words of its locale have
   * loaded.
   */
  static async of(host: EditedHost): Promise<WrittenAnswerEditing> {
    const editing = new WrittenAnswerEditing(host);
    editing.#words.locale();
    await editing.#words.loading;
    return editing;
  }

  /**
   * The controls above the fields, named by the locale's words once they
   * have loaded, and the status region that says what was refused.
   */
  controls() {
    const locale = this.#words.locale();
    if (locale === undefined) {
      return html``;
    }
    const words = locale.strings.editing;
    const takesInput = !this.#host.readOnly;
    const isAvailable: Readonly<Record<Edit, boolean>> = {
      cut: takesInput && this.#hasSelection,
      copy: takesInput && this.#hasSelection,
      paste: takesInput && this.#clipboard !== "",
      undo: takesInput && this.#undo.length > 0,
      redo: takesInput && this.#redo.length > 0,
    };
    return html`<div
        part="editing"
        class="editing"
        role="group"
        aria-label=${words.label}
        lang=${locale.language}
      >
        ${(Object.keys(KEYS) as Edit[]).map(
          (edit) =>
            html`<button
              type="button"
              class="provatia-button"
              aria-disabled=${isAvailable[edit] ? "false" : "true"}
              aria-keyshortcuts=${KEYS[edit]}
              @mousedown=${(event: Event) => {
                // The field keeps the focus and its selection.
                event.preventDefault();
              }}
              @click=${() => {
                this.#edit(edit, this.#field ?? this.#fields()[0]);
              }}
            >
              ${words[edit]}
            </button>`,
        )}
      </div>
      <span class="announcement" role="status" lang=${locale.language}
        >${this.#status}</span
      >`;
  }

  /** The fields of the host, in order. */
  #fields(): HTMLTextAreaElement[] {
    return [...this.#host.renderRoot.querySelectorAll("textarea")];
  }

  /** Does the edit of a letter pressed with Control or Command. */
  #pressed(event: KeyboardEvent): void {
    const field = fieldOf(event);
    if (
      field === undefined ||
      !(event.ctrlKey || event.metaKey) ||
      event.altKey
    ) {
      return;
    }
    let edit = EDIT_OF_KEY[event.key.toLowerCase()];
    if (edit === undefined) {
      return;
    }
    if (edit === "undo" && event.shiftKey) {
      edit = "redo";
    }
    event.preventDefault();
    if (this.#host.readOnly) {
      return;
    }
    if (edit === "paste" && this.#clipboard === "") {
      this.#say(this.#words.locale()?.strings.editing.outside ?? "");
      return;
    }
    this.#edit(edit, field);
  }

  /**
   * Refuses text from outside the box, takes the browser's own undo as the
   * box's, and keeps the state before typing or a deletion that starts a
   * run, for Undo.
   */
  #changing(event: InputEvent): void {
    const field = fieldOf(event);
    if (field === undefined) {
      return;
    }
    const kind = event.inputType;
    if (FROM_OUTSIDE.has(kind) || kind === "deleteByDrag") {
      event.preventDefault();
      this.#say(this.#words.locale()?.strings.editing.outside ?? "");
    } else if (kind === "historyUndo" || kind === "historyRedo") {
      event.preventDefault();
      this.#edit(kind === "historyUndo" ? "undo" : "redo", field);
    } else if (kind === "deleteByCut") {
      event.preventDefault();
    } else {
      this.#keep(field, kind.startsWith("delete") ? "deletion" : "typing");
    }
  }

  /** Does `edit` in `field`; nothing where it has nothing to do. */
  #edit(edit: Edit, field: HTMLTextAreaElement | undefined): void {
    if (field === undefined || this.#host.readOnly) {
      return;
    }
    const { value, selectionStart: start, selectionEnd: end } = field;
    if (edit === "undo" || edit === "redo") {
      const [from, to] =
        edit === "undo" ? [this.#undo, this.#redo] : [this.#redo, this.#undo];
      const snapshot = from.pop();
      if (snapshot === undefined) {
        return;
      }
      const changed = this.#fields()[snapshot.index];
      if (changed === undefined) {
        return;
      }
      to.push(snapshotOf(changed, snapshot.index));
      this.#run = undefined;
      this.#set(changed, snapshot.value, snapshot.start, snapshot.end);
      return;
    }
    if (edit === "paste") {
      if (this.#clipboard === "") {
        return;
      }
      this.#keep(field);
      const after = start + this.#clipboard.length;
      this.#set(
        field,
        value.slice(0, start) + this.#clipboard + value.slice(end),
        after,
        after,
      );
      return;
    }
    if (start === end) {
      return;
    }
    this.#clipboard = value.slice(start, end);
    if (edit === "cut") {
      this.#keep(field);
      this.#set(field, value.slice(0, start) + value.slice(end), start, start);
      this.#hasSelection = false;
    }
    this.#host.requestUpdate();
  }

  /**
   * Keeps the state of `field` for Undo, unless the change is of `kind` and
   * continues the run of the last, within the pause that ends one.
   */
  #keep(field: HTMLTextAreaElement, kind?: string): void {
    const index = this.#fields().indexOf(field);
    const now = performance.now();
    const run = this.#run;
    if (
      kind === undefined ||
      run?.kind !== kind ||
      run.index !== index ||
      now - run.at > RUN_PAUSE_MILLISECONDS
    ) {
      this.#undo = [...this.#undo, snapshotOf(field, index)].slice(
        -MAX_UNDO_STEPS,
      );
    }
    this.#run = kind === undefined ? undefined : { kind, index, at: now };
    this.#redo = [];
    this.#host.requestUpdate();
  }

  /**
   * Gives `field` the text `value` with the selection from `start` to
   * `end`, which reaches the component as the candidate's typing does.
   */
  #set(
    field: HTMLTextAreaElement,
    value: string,
    start: number,
    end: number,
  ): void {
    field.value = value;
    field.setSelectionRange(start, end);
    field.dispatchEvent(
      new InputEvent("input", { bubbles: true, composed: true }),
    );
    this.#host.requestUpdate();
  }

  /** Has the status region say `text`, again where it said it last. */
  #say(text: string): void {
    this.#status = "";
    this.#host.requestUpdate();
    void this.#host.updateComplete.then(() => {
      this.#status = text;
      this.#host.requestUpdate();
    });
  }
}
