/**
 * The candidate's highlights in an item renderer, with their notes, which
 * the item renderer loads once the candidate first highlights or selects
 * text, or the host gives it a highlight (`specs/player/shell`
 * "Highlights" and "Notes on a highlight").
 */
import {
  type Highlight,
  type HighlightId,
  type HighlightRegion,
  MAX_HIGHLIGHTS,
  MAX_NOTE_LENGTH,
} from "@provatia/attempt-controller";
import type { ItemKey } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { HIGHLIGHT } from "@provatia/tokens/parts/highlight";
import { moveFocus } from "@provatia/tokens/presses";
import { css, type CSSResult, html, nothing, render } from "lit";

import type { ProvatiaItem } from "../item/item.js";
import type { ItemRendering } from "../item/item-rendering.js";
import type { HighlightStrings, Locale } from "../locales/locale.js";
import { shippedWords } from "../locales/selection.js";
import {
  ADDED,
  boxOf,
  markOf,
  regionText,
  unbrokenTexts,
  uncovered,
  unwrap,
  wrap,
} from "./marked-text.js";
import { offsetIn, selectedRange } from "./selected-text.js";

/**
 * The candidate asks to highlight a passage of the text of an item or a
 * shared stimulus: dispatched by the item renderer, it bubbles to the host,
 * which holds the highlight and gives it back in the renderer's
 * `highlights`.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener("provatia-highlight-text", (event) => {
 *   console.log(`highlight ${event.text} in ${event.region.identifier}`);
 * });
 * ```
 */
export class HighlightTextEvent extends Event {
  static readonly type = "provatia-highlight-text";

  /** Where the passage is. */
  readonly region: HighlightRegion;

  /** Where it starts and ends in the text of its region. */
  readonly start: number;
  readonly end: number;

  /** Its text. */
  readonly text: string;

  constructor(
    region: HighlightRegion,
    start: number,
    end: number,
    text: string,
  ) {
    super(HighlightTextEvent.type, { bubbles: true, composed: true });
    this.region = region;
    this.start = start;
    this.end = end;
    this.text = text;
  }
}

/**
 * The candidate asks to change a highlight: to write its note, or to take
 * it off with its note where `note` is `undefined`. Dispatched by the item
 * renderer, it bubbles to the host.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener("provatia-change-highlight", (event) => {
 *   console.log(event.id, event.note ?? "taken off");
 * });
 * ```
 */
export class ChangeHighlightEvent extends Event {
  static readonly type = "provatia-change-highlight";

  /** The highlight. */
  readonly id: HighlightId;

  /** Its note, or `undefined` to take the highlight off. */
  readonly note: string | undefined;

  constructor(id: HighlightId, note: string | undefined) {
    super(ChangeHighlightEvent.type, { bubbles: true, composed: true });
    this.id = id;
    this.note = note;
  }
}

declare global {
  interface HTMLElementEventMap {
    "provatia-highlight-text": HighlightTextEvent;
    "provatia-change-highlight": ChangeHighlightEvent;
  }
}

/** A region of text shown, and the shadow root that holds it. */
interface ShownRegion {
  readonly region: HighlightRegion;
  readonly root: ShadowRoot;
}

/** Whether `one` and `other` are the same region. */
function isSameRegion(one: HighlightRegion, other: HighlightRegion): boolean {
  return one.kind === other.kind && one.identifier === other.identifier;
}

/** Whether nothing covers the middle of `box`, that of a word in `root`. */
function isInSight(
  root: ShadowRoot,
  { x, y, width, height }: DOMRect,
): boolean {
  return root.contains(root.elementFromPoint(x + width / 2, y + height / 2));
}

/** What the item renderer shows, which the highlights are drawn in. */
interface HighlightView {
  /** The regions, in the order the candidate reads them. */
  readonly regions: readonly ShownRegion[];
  /** The attempt's highlights, those of other regions among them. */
  readonly highlights: readonly Highlight[];
  /** Whether the candidate may write a note on a highlight. */
  readonly hasNotes: boolean;
  readonly locale: Locale;
  /** The words of highlights and notes, in the locale's language. */
  readonly words: HighlightStrings;
  /** The language of the content, whose words the keyboard chooses. */
  readonly language: string;
}

/**
 * The words of highlights and notes of `locale`: those it gives, else
 * those of its language that the player ships, loaded once asked for.
 */
function wordsOf(locale: Locale): Promise<HighlightStrings> {
  return shippedWords(locale, "highlights", {
    en: async () =>
      (await import("../locales/highlights-english.js")).ENGLISH_HIGHLIGHTS,
    id: async () =>
      (await import("../locales/highlights-indonesian.js"))
        .INDONESIAN_HIGHLIGHTS,
  });
}

/**
 * The regions `item` shows in `rendering`, the item of the key `key`: its
 * stimuli, then its body.
 */
function regionsOf(
  item: ProvatiaItem,
  rendering: ItemRendering,
  key: ItemKey | undefined,
): ShownRegion[] {
  const shown: [HighlightRegion, HTMLElement | undefined][] = [
    ...rendering.stimuli.map(
      ({ region }, index): [HighlightRegion, HTMLElement] => [
        { kind: "stimulus", identifier: item.stimuli[index]?.identifier ?? "" },
        region,
      ],
    ),
    [{ kind: "item", identifier: key ?? "" }, rendering.body],
  ];
  return shown.flatMap(([region, element]) =>
    element?.shadowRoot == null || region.identifier === ""
      ? []
      : [{ region, root: element.shadowRoot }],
  );
}

/**
 * The highlights of the content, drawn by more than colour: the theme's
 * highlighter and an underline, which forced colours keep. The words of
 * a highlight are its control, a target in a sentence, which WCAG 2.2,
 * 2.5.8, exempts from the size of targets.
 */
const CONTENT_STYLES = css`
  /* The words alone, so that the highlighter lies over no other text. */
  mark[data-provatia-highlight] {
    margin-inline: 0;
    padding-inline: 0;
    text-decoration: underline var(--provatia-semantic-size-border-selected);
    text-underline-offset: var(--provatia-semantic-size-border-selected);
    cursor: pointer;
  }
  mark[data-provatia-highlight="pending"] {
    /* Clear of the keys told below, as each word chosen comes in sight. */
    scroll-margin-block: calc(6 * var(--provatia-semantic-size-target));
    /* One line around all of them, though they are in a mark for each part of
       a highlight they run over. */
    border: 0 solid var(--provatia-semantic-color-focus);
    border-block-width: var(--provatia-semantic-size-focus-width);
    box-decoration-break: slice;
    cursor: auto;
  }
  mark[data-provatia-highlight="pending"].first {
    margin-inline-start: calc(-1 * var(--provatia-semantic-size-focus-width));
    border-inline-start-width: var(--provatia-semantic-size-focus-width);
  }
  mark[data-provatia-highlight="pending"].last {
    margin-inline-end: calc(-1 * var(--provatia-semantic-size-focus-width));
    border-inline-end-width: var(--provatia-semantic-size-focus-width);
  }
  svg[data-provatia-highlight] {
    inline-size: var(--provatia-semantic-size-icon);
    block-size: var(--provatia-semantic-size-icon);
    margin-inline-start: var(--provatia-semantic-space-gap-small);
    vertical-align: middle;
    fill: var(--provatia-semantic-color-text-on-highlight);
  }
`;

/** The styles of what the highlights show beside the content. */
const OWN_STYLES = css`
  /* What is shown stands in the item itself, for as long as which the box of
     what is told stays in sight. */
  .highlights,
  .highlights > div {
    display: contents;
  }
  [part="highlight-told"] {
    /* Above what content lays over the question. */
    position: relative;
    z-index: 1;
    box-sizing: border-box;
    inline-size: min(var(--provatia-semantic-size-column), 100%);
    margin-block: var(--provatia-semantic-space-gap-large) 0;
    padding: var(--provatia-semantic-space-inset-region);
  }
  /* On a screen of which it leaves enough for the question. */
  @media (height >= 30rem) {
    [part="highlight-told"] {
      position: sticky;
      /* Clear of what a host keeps in sight below the item. */
      inset-block-end: calc(3 * var(--provatia-semantic-size-target));
    }
  }
  [part="highlight"] {
    /* Above what content lays over the question. */
    position: relative;
    z-index: 1;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--provatia-semantic-space-gap-medium);
    inline-size: min(var(--provatia-semantic-size-column), 100%);
    margin-block-start: var(--provatia-semantic-space-gap-large);
    padding: var(--provatia-semantic-space-inset-region);
  }
  /* Clear of what a host keeps in sight above and below the item. */
  [part="highlight"],
  [part="highlight"] * {
    scroll-margin-block: calc(3 * var(--provatia-semantic-size-target));
  }
  [part="highlight"] p {
    margin: 0;
  }
  [part="highlight"] textarea {
    resize: vertical;
  }
  [part="highlight"] .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--provatia-semantic-space-gap-small);
  }
  .layout[role="application"]:focus {
    outline: none;
  }
  .unseen {
    position: absolute;
    inline-size: var(--provatia-semantic-size-border-default);
    block-size: var(--provatia-semantic-size-border-default);
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
`;

/** A note, at the end of a highlight that has one. */
const NOTE =
  '<svg data-provatia-highlight viewBox="0 0 20 20" aria-hidden="true"><path d="M4 3h12v10l-4 4H4zm1.5 1.5v11h5.5v-4h3.5v-7zM7 7h6v1.5H7zm0 3h4v1.5H7z"/></svg>';

/**
 * A `style` element of `sheets`, which a shadow root holds whatever
 * stylesheets it adopts, as the presentation of the supports replaces
 * them.
 */
function styleOf(
  sheets: readonly (CSSStyleSheet | CSSResult)[],
): HTMLStyleElement {
  const style = document.createElement("style");
  style.textContent = sheets
    .map((sheet) =>
      sheet instanceof CSSStyleSheet
        ? [...sheet.cssRules].map(({ cssText }) => cssText).join("\n")
        : sheet.cssText,
    )
    .join("\n");
  return style;
}

/** A word the keyboard chooses: its region, by index, and its passage. */
interface Word {
  readonly region: number;
  readonly start: number;
  readonly end: number;
}

/** A passage of a region, by index, from `start` to `end`. */
interface Passage {
  readonly region: number;
  readonly start: number;
  readonly end: number;
}

/** The words the keyboard chooses among, and those chosen, by index. */
interface Choosing {
  readonly words: readonly Word[];
  anchor: number;
  focus: number;
  readonly layout: HTMLElement;
  /** What had the focus before. */
  readonly returning: HTMLElement | undefined;
}

/** The highlights drawn in a region. */
interface DrawnHighlights {
  /** Which they are and where, by which others are told from them. */
  readonly passages: string;
  /** The control of each its region still holds the text of. */
  readonly controls: ReadonlyMap<HighlightId, HTMLElement>;
}

/**
 * The highlights of one item renderer: draws them in its content, offers
 * each a control that opens its note, and lets the candidate highlight
 * text they select, or words they choose by the keyboard. The host holds
 * the highlights, as a `HighlightTextEvent` and a `ChangeHighlightEvent`
 * ask it to.
 */
export class Highlights {
  readonly #host: HTMLElement;
  /** Where the status, the keys, and an open highlight are shown. */
  readonly #shown = document.createElement("div");
  #view: HighlightView | undefined;
  /** The highlights drawn, by the root of their region. */
  readonly #drawn = new WeakMap<ShadowRoot, DrawnHighlights>();
  /** The highlight whose note is open. */
  #open: HighlightId | undefined;
  /** What the status says. */
  #status = "";
  /**
   * Whether the status is shown too, as nothing else on the page shows why
   * "Highlight" did nothing.
   */
  #isShown = false;
  /** The words the keyboard chooses among, while it does. */
  #choosing: Choosing | undefined;
  /** The passage whose highlight takes the focus once it is drawn. */
  #focusing: Passage | undefined;
  /**
   * The text selected as the pointer last went down, which a press of
   * "Highlight" by touch clears before the press is a click.
   */
  #pressed: Passage | undefined;

  /** The highlights of `host`, an item renderer whose shadow root is `root`. */
  constructor(host: HTMLElement, root: ShadowRoot) {
    this.#host = host;
    this.#shown.className = "highlights";
    this.#shown.append(
      styleOf([BUTTON, FIELD, FLOATING, FOCUS, OWN_STYLES]),
      document.createElement("div"),
    );
    root.append(this.#shown);
  }

  /**
   * Follows the presses of the page, until `signal` is aborted, as when
   * the item renderer leaves it: the text selected as the pointer goes
   * down, and a key, after which what is selected then counts. The next
   * press, once it is whole, takes away a status that is shown.
   */
  listen(signal: AbortSignal): void {
    document.addEventListener(
      "pointerdown",
      () => {
        this.#pressed = this.#selected();
      },
      { capture: true, signal },
    );
    document.addEventListener(
      "keydown",
      () => {
        this.#pressed = undefined;
        this.#hideStatus();
      },
      { capture: true, signal },
    );
    document.addEventListener(
      "click",
      () => {
        this.#hideStatus();
      },
      { capture: true, signal },
    );
  }

  /**
   * Draws the highlights of `item`, which shows `rendering` of the item of
   * the key `key`, where they differ from those last drawn, once the words
   * of its locale have loaded.
   */
  async show(
    item: ProvatiaItem,
    rendering: ItemRendering,
    key: ItemKey | undefined,
  ): Promise<void> {
    const { locale } = item;
    const words =
      this.#view?.locale === locale ? this.#view.words : await wordsOf(locale);
    const view: HighlightView = {
      regions: regionsOf(item, rendering, key),
      highlights: item.highlights,
      hasNotes: item.supports.names.has("note-taking-on-screen"),
      locale,
      words,
      language: rendering.language ?? locale.language,
    };
    const last = this.#view;
    if (
      last?.highlights === view.highlights &&
      last.hasNotes === view.hasNotes &&
      last.locale === view.locale &&
      last.regions.length === view.regions.length &&
      last.regions.every(
        ({ root, region }, index) =>
          root === view.regions[index]?.root &&
          region.identifier === view.regions[index].region.identifier,
      )
    ) {
      return;
    }
    if (
      last?.regions.some(
        ({ root }, index) => root !== view.regions[index]?.root,
      ) === true
    ) {
      this.#stopChoosing(false);
      // It told of the text shown before.
      this.#status = "";
    }
    this.#view = view;
    if (
      this.#open !== undefined &&
      !view.highlights.some(
        ({ id, region }) =>
          id === this.#open &&
          view.regions.some((shown) => isSameRegion(shown.region, region)),
      )
    ) {
      this.#close(false);
      return;
    }
    this.#draw();
  }

  /**
   * Highlights the text the candidate selected in the regions shown, or,
   * where none is selected, lets them choose words by the keyboard.
   */
  highlight(): void {
    const passage = this.#selected() ?? this.#pressed;
    this.#pressed = undefined;
    if (passage === undefined) {
      this.#choose();
    } else {
      document.getSelection()?.removeAllRanges();
      // A press by touch leaves the focus where words are chosen.
      this.#stopChoosing(false);
      this.#highlightPassage(passage);
    }
  }

  /** Closes the open note when the candidate points outside it. */
  readonly #onPointer = (event: PointerEvent): void => {
    if (!event.composedPath().some((target) => target === this.#panel())) {
      this.#close(false);
    }
  };

  /** The passage the candidate selected in a region shown, if any. */
  #selected(): Passage | undefined {
    const roots = this.#view?.regions.map(({ root }) => root) ?? [];
    const range = selectedRange(roots);
    const region = roots.findIndex(
      (root) => range !== undefined && root.contains(range.start[0]),
    );
    const root = roots[region];
    if (range === undefined || root === undefined) {
      return undefined;
    }
    const text = regionText(root);
    return {
      region,
      start: offsetIn(text, ...range.start),
      end: root.contains(range.end[0])
        ? offsetIn(text, ...range.end)
        : text.text.length,
    };
  }

  /** The panel of the highlight whose note is open, if one is. */
  #panel(): Element | null {
    return this.#shown.querySelector('[part="highlight"]');
  }

  /** The highlights of the region at `index` shown, in the order of the text. */
  #highlightsOf(index: number): Highlight[] {
    const shown = this.#view?.regions[index];
    if (shown === undefined) {
      return [];
    }
    return (this.#view?.highlights ?? [])
      .filter(({ region }) => isSameRegion(region, shown.region))
      .sort((first, second) => first.start - second.start);
  }

  /**
   * Asks the host to highlight what `passage` holds that no highlight
   * does, and says what was highlighted, or that the attempt holds as many
   * highlights as it may.
   */
  #highlightPassage(passage: Passage): void {
    const view = this.#view;
    const shown = view?.regions[passage.region];
    if (view === undefined || shown === undefined) {
      return;
    }
    const { text } = regionText(shown.root);
    const added = uncovered(
      text,
      Math.min(passage.start, passage.end),
      Math.max(passage.start, passage.end),
      this.#highlightsOf(passage.region).filter(
        (highlight) =>
          text.slice(highlight.start, highlight.end) === highlight.text,
      ),
    );
    const [first] = added;
    if (first === undefined) {
      return;
    }
    const { words } = view;
    if (view.highlights.length + added.length > MAX_HIGHLIGHTS) {
      this.#show(words.full(MAX_HIGHLIGHTS));
      return;
    }
    this.#focusing = { region: passage.region, ...first };
    for (const { start, end } of added) {
      this.#host.dispatchEvent(
        new HighlightTextEvent(
          shown.region,
          start,
          end,
          text.slice(start, end),
        ),
      );
    }
    this.#say(
      words.highlighted(
        added.map(({ start, end }) => text.slice(start, end)).join(" "),
      ),
    );
  }

  /** Says `words` in the status, which shows them where `isShown`. */
  #say(words: string, isShown = false): void {
    this.#status = words;
    this.#isShown = isShown;
    if (this.#view !== undefined) {
      this.#drawShown(this.#view);
    }
  }

  /** Says `words` in the status and shows them, until the next press. */
  #show(words: string): void {
    this.#say(words, true);
    this.#shown
      .querySelector('[role="status"]')
      ?.scrollIntoView({ block: "nearest" });
  }

  /** Empties the status, if it is shown. */
  #hideStatus(): void {
    if (this.#isShown) {
      this.#say("");
    }
  }

  /**
   * Lets the candidate choose words by the keyboard in the item's
   * layout, which takes the keys as an application while they do, since
   * a screen reader otherwise keeps the arrow keys for itself.
   */
  #choose(): void {
    const view = this.#view;
    const layout = this.#shown.parentNode?.querySelector(".layout");
    if (view === undefined || !(layout instanceof HTMLElement)) {
      return;
    }
    const segmenter = new Intl.Segmenter(view.language, {
      granularity: "word",
    });
    const range = document.createRange();
    let firstInSight: number | undefined;
    const words: Word[] = [];
    view.regions.forEach(({ root }, region) => {
      const { runs } = regionText(root);
      for (const { start: from, text } of unbrokenTexts(runs)) {
        for (const { index, isWordLike, segment } of segmenter.segment(text)) {
          const start = from + index;
          const word = { region, start, end: start + segment.length };
          const box =
            isWordLike === true ? boxOf(runs, word, range) : undefined;
          if (box === undefined) {
            continue;
          }
          if (firstInSight === undefined && isInSight(root, box)) {
            firstInSight = words.length;
          }
          words.push(word);
        }
      }
    });
    if (words.length === 0) {
      this.#show(view.words.nothing);
      return;
    }
    const active = this.#host.getRootNode() as Document | ShadowRoot;
    this.#choosing = {
      words,
      anchor: firstInSight ?? 0,
      focus: firstInSight ?? 0,
      layout,
      returning:
        active.activeElement instanceof HTMLElement
          ? active.activeElement
          : undefined,
    };
    // The keys, which the drawing of the words chosen shows, describe it.
    layout.setAttribute("role", "application");
    layout.setAttribute("aria-label", view.words.choosing);
    layout.setAttribute("aria-describedby", "highlight-keys");
    layout.tabIndex = -1;
    // Before the words are drawn, which takes the control of a highlight that
    // has the focus out of the layout, as a candidate leaving it would.
    moveFocus(() => {
      layout.focus({ preventScroll: true });
    });
    layout.addEventListener("keydown", this.#onKey);
    layout.addEventListener("focusout", this.#onLeave);
    this.#chosen();
  }

  readonly #onKey = (event: KeyboardEvent): void => {
    const choosing = this.#choosing;
    if (choosing === undefined) {
      return;
    }
    const last = choosing.words.length - 1;
    const isRightToLeft = choosing.layout.matches(":dir(rtl)");
    const { focus } = choosing;
    const moves: Readonly<Record<string, () => number>> = {
      ArrowRight: () => focus + (isRightToLeft ? -1 : 1),
      ArrowLeft: () => focus + (isRightToLeft ? 1 : -1),
      ArrowDown: () => this.#acrossLines(choosing, 1),
      ArrowUp: () => this.#acrossLines(choosing, -1),
      Home: () => 0,
      End: () => last,
    };
    const move = moves[event.key];
    if (move !== undefined) {
      choosing.focus = Math.min(Math.max(move(), 0), last);
      if (!event.shiftKey) {
        choosing.anchor = choosing.focus;
      }
      this.#chosen();
    } else if (event.key === "Enter" || event.key === " ") {
      const passage = this.#chosenPassage();
      this.#stopChoosing(false);
      if (passage !== undefined) {
        this.#highlightPassage(passage);
      }
    } else if (event.key === "Escape") {
      this.#stopChoosing(true);
    } else {
      return;
    }
    event.preventDefault();
  };

  /**
   * The word nearest to the focus on the next line, where `step` is 1, or on
   * the one before, where it is -1; the focus where there is no such line.
   */
  #acrossLines({ words, focus }: Choosing, step: 1 | -1): number {
    const range = document.createRange();
    const runs = this.#view?.regions.map(({ root }) => regionText(root).runs);
    const boxes = words.map(
      (word) => boxOf(runs?.[word.region] ?? [], word, range) ?? new DOMRect(),
    );
    const isBeside = (index: number, other: number): boolean => {
      const [one, two] = [boxes[index], boxes[other]];
      return (
        one !== undefined &&
        two !== undefined &&
        words[index]?.region === words[other]?.region &&
        Math.abs(one.top + one.bottom - two.top - two.bottom) <
          Math.max(one.height, two.height)
      );
    };
    const distance = (index: number): number =>
      Math.abs((boxes[index]?.x ?? 0) - (boxes[focus]?.x ?? 0));
    let first = focus + step;
    while (isBeside(first, focus)) {
      first += step;
    }
    let nearest = first;
    for (let index = first; isBeside(index, first); index += step) {
      if (distance(index) < distance(nearest)) {
        nearest = index;
      }
    }
    return nearest in words ? nearest : focus;
  }

  readonly #onLeave = (event: FocusEvent): void => {
    const choosing = this.#choosing;
    if (
      choosing !== undefined &&
      !choosing.layout.contains(event.relatedTarget as Node | null)
    ) {
      this.#stopChoosing(false);
    }
  };

  /**
   * The passage of the words chosen: from the anchor to the focus, within
   * the region of the focus.
   */
  #chosenPassage(): Passage | undefined {
    const choosing = this.#choosing;
    const focus = choosing?.words[choosing.focus];
    if (choosing === undefined || focus === undefined) {
      return undefined;
    }
    const inRegion = choosing.words.filter(
      ({ region }) => region === focus.region,
    );
    const anchor =
      choosing.words[choosing.anchor]?.region === focus.region
        ? choosing.words[choosing.anchor]
        : choosing.anchor < choosing.focus
          ? inRegion[0]
          : inRegion.at(-1);
    const [first, second] = [anchor ?? focus, focus].sort(
      (one, other) => one.start - other.start,
    ) as [Word, Word];
    return { region: focus.region, start: first.start, end: second.end };
  }

  /** Draws the words chosen, says them, and has the last one moved to in sight. */
  #chosen(): void {
    const choosing = this.#choosing;
    const passage = this.#chosenPassage();
    const root = this.#view?.regions[passage?.region ?? -1]?.root;
    if (choosing === undefined || passage === undefined || root === undefined) {
      return;
    }
    this.#drawPending();
    this.#say(regionText(root).text.slice(passage.start, passage.end));
    const end = choosing.focus < choosing.anchor ? "first" : "last";
    root
      .querySelector(`mark[data-provatia-highlight="pending"].${end}`)
      ?.scrollIntoView({ block: "nearest" });
  }

  /**
   * Stops the keyboard's choosing, giving the focus back to where it was
   * before where `isReturning`.
   */
  #stopChoosing(isReturning: boolean): void {
    const choosing = this.#choosing;
    if (choosing === undefined) {
      return;
    }
    this.#choosing = undefined;
    const { layout, returning } = choosing;
    layout.removeEventListener("keydown", this.#onKey);
    layout.removeEventListener("focusout", this.#onLeave);
    for (const name of ["role", "aria-label", "aria-describedby", "tabindex"]) {
      layout.removeAttribute(name);
    }
    this.#status = "";
    this.#draw();
    if (isReturning) {
      returning?.focus();
    }
  }

  /** Opens the note of the highlight `id`. */
  #openNote(id: HighlightId): void {
    this.#open = id;
    document.addEventListener("pointerdown", this.#onPointer);
    this.#draw();
    const panel = this.#panel();
    panel?.scrollIntoView({ block: "nearest" });
    moveFocus(() => {
      panel
        ?.querySelector<HTMLElement>("textarea, button")
        ?.focus({ preventScroll: true });
    });
  }

  /**
   * Closes the note open, giving the focus back to its highlight's control
   * where `isReturning`.
   */
  #close(isReturning: boolean): void {
    const id = this.#open;
    this.#open = undefined;
    document.removeEventListener("pointerdown", this.#onPointer);
    this.#draw();
    if (isReturning && id !== undefined) {
      moveFocus(() => {
        this.#control(id)?.focus();
      });
    }
  }

  /** The control of the highlight `id`, where it is drawn. */
  #control(id: HighlightId): HTMLElement | undefined {
    for (const { root } of this.#view?.regions ?? []) {
      const control = this.#drawn.get(root)?.controls.get(id);
      if (control !== undefined) {
        return control;
      }
    }
    return undefined;
  }

  /**
   * Draws the highlights of each region that shows others than before, what
   * their controls say, the words the keyboard chooses, the status, and the
   * open note.
   */
  #draw(): void {
    const view = this.#view;
    if (view === undefined) {
      return;
    }
    let focused: HTMLElement | undefined;
    view.regions.forEach(({ root }, index) => {
      const highlights = this.#highlightsOf(index);
      const controls = this.#drawRegion(root, highlights);
      for (const highlight of highlights) {
        const control = controls.get(highlight.id);
        if (control === undefined) {
          continue;
        }
        this.#describe(control, highlight, view.words);
        const focusing = this.#focusing;
        if (focusing?.region === index && focusing.start === highlight.start) {
          this.#focusing = undefined;
          focused = control;
        }
      }
    });
    this.#drawPending();
    this.#drawShown(view);
    // Without `moveFocus`: who writes a note presses Enter again at once.
    focused?.focus();
  }

  /**
   * Draws `highlights`, those of the region `root` holds, unless it shows them
   * already, and gives the control of each whose text it still holds.
   */
  #drawRegion(
    root: ShadowRoot,
    highlights: readonly Highlight[],
  ): ReadonlyMap<HighlightId, HTMLElement> {
    const passages = highlights
      .map(({ id, start, end }) => `${id} ${String(start)} ${String(end)}`)
      .join();
    const last = this.#drawn.get(root);
    if (last?.passages === passages) {
      return last.controls;
    }
    if (last === undefined) {
      root.append(styleOf([HIGHLIGHT, FOCUS, CONTENT_STYLES]));
    }
    unwrap(root);
    const { runs, text } = regionText(root);
    const controls = new Map<HighlightId, HTMLElement>();
    for (const { id, start, end, text: held } of highlights) {
      const marks =
        text.slice(start, end) === held
          ? wrap(runs, start, end, () => {
              const mark = markOf(id);
              mark.addEventListener("click", () => {
                if (document.getSelection()?.isCollapsed !== false) {
                  this.#openNote(id);
                }
              });
              return mark;
            })
          : [];
      // The words of its last mark are its control.
      const holder = marks.at(-1);
      if (holder !== undefined) {
        const control = this.#controlFor(id);
        control.append(...holder.childNodes);
        holder.append(control);
        controls.set(id, control);
      }
    }
    this.#drawn.set(root, { passages, controls });
    return controls;
  }

  /** The control, still empty, that opens the note of the highlight `id`. */
  #controlFor(id: HighlightId): HTMLElement {
    const control = document.createElement("span");
    control.setAttribute("role", "button");
    control.tabIndex = 0;
    control.setAttribute(ADDED, id);
    control.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        this.#openNote(id);
      }
    });
    return control;
  }

  /**
   * Has `control` say, in `words`, which highlight it opens, whether it has a
   * note, with a sign of it, and whether that is open.
   */
  #describe(
    control: HTMLElement,
    { id, note, text }: Highlight,
    words: HighlightStrings,
  ): void {
    const label = note === "" ? words.named(text) : words.noted(text);
    if (control.ariaLabel !== label) {
      control.ariaLabel = label;
    }
    const isOpen = String(this.#open === id);
    if (control.ariaExpanded !== isOpen) {
      control.ariaExpanded = isOpen;
    }
    const sign = control.querySelector(`svg[${ADDED}]`);
    if (note === "") {
      sign?.remove();
    } else if (sign === null) {
      control.insertAdjacentHTML("beforeend", NOTE);
    }
  }

  /** Draws the words the keyboard chooses, in place of those drawn before. */
  #drawPending(): void {
    const pending = this.#chosenPassage();
    this.#view?.regions.forEach(({ root }, index) => {
      unwrap(root, "pending");
      if (pending?.region === index) {
        const marks = wrap(
          regionText(root).runs,
          pending.start,
          pending.end,
          () => markOf("pending"),
        );
        marks[0]?.classList.add("first");
        marks.at(-1)?.classList.add("last");
      }
    });
  }

  /** Draws the status, the keys, and the open note beside the content. */
  #drawShown({ highlights, hasNotes, locale, words }: HighlightView): void {
    const { language } = locale;
    const open = highlights.find(({ id }) => id === this.#open);
    render(
      html`<p
          part=${this.#isShown ? "highlight-told" : nothing}
          class=${this.#isShown ? "provatia-floating" : "unseen"}
          role="status"
          lang=${language}
        >
          ${this.#status}
        </p>
        <p
          id="highlight-keys"
          part="highlight-told"
          class="provatia-floating"
          ?hidden=${this.#choosing === undefined}
          lang=${language}
        >
          ${words.keys}
        </p>
        ${
          open === undefined
            ? nothing
            : html`<div
                part="highlight"
                class="provatia-floating"
                role="dialog"
                aria-labelledby="highlight-title"
                lang=${language}
                @keydown=${(event: KeyboardEvent) => {
                  if (event.key === "Escape") {
                    event.preventDefault();
                    this.#close(true);
                  }
                }}
              >
                <p id="highlight-title">${words.named(open.text)}</p>
                ${
                  hasNotes
                    ? html`<div class="provatia-field">
                        <label for="highlight-note" class="provatia-field-label"
                          >${words.note}</label
                        >
                        <textarea
                          id="highlight-note"
                          class="provatia-field-control"
                          rows="4"
                          maxlength=${MAX_NOTE_LENGTH}
                          aria-describedby="highlight-device highlight-full"
                          .value=${open.note}
                          @input=${(event: Event) => {
                            this.#host.dispatchEvent(
                              new ChangeHighlightEvent(
                                open.id,
                                (event.target as HTMLTextAreaElement).value,
                              ),
                            );
                          }}
                        ></textarea>
                        <p
                          id="highlight-device"
                          class="provatia-field-description"
                        >
                          ${words.onDevice}
                        </p>
                        <p id="highlight-full" role="status">
                          ${
                            open.note.length >= MAX_NOTE_LENGTH
                              ? words.noteFull(MAX_NOTE_LENGTH)
                              : nothing
                          }
                        </p>
                      </div>`
                    : nothing
                }
                <div class="actions">
                  <button
                    class="provatia-button"
                    @click=${() => {
                      this.#close(false);
                      this.#host.dispatchEvent(
                        new ChangeHighlightEvent(open.id, undefined),
                      );
                      this.#say(words.removed);
                      this.#host.tabIndex = -1;
                      this.#host.focus();
                    }}
                  >
                    ${words.remove}
                  </button>
                  <button
                    class="provatia-button"
                    @click=${() => {
                      this.#close(true);
                    }}
                  >
                    ${words.close}
                  </button>
                </div>
              </div>`
        }`,
      this.#shown.lastElementChild as HTMLElement,
    );
  }
}
