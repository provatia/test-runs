import { MATHML_NAMESPACE } from "../content/content-document.js";
import { onUnloaded, playMedia } from "../content/play-media.js";
import type { InteractionComponent } from "../interactions/renderer.js";
import { textAlternativeOf } from "../interactions/text-alternative.js";
import { languageOf } from "./languages.js";
import { speak } from "./speech.js";
import { spokenIn, withNamedLetters } from "./spoken-formula.js";
import { type SpokenSettings, spokenSettings } from "./spoken-settings.js";

/**
 * A part of content read aloud: a block's text, or as much of it as is in one
 * language, a BCP 47 language tag where the content gives one, which speech
 * synthesis speaks; or the recording of a `spoken` card, played as authored in
 * place of the text of `shown`, which refers to it.
 */
type ReadSegment =
  | { readonly text: string; readonly language: string | undefined }
  | { readonly recording: HTMLAudioElement; readonly shown: Element };

/**
 * The elements whose content is never read: none holds text to read, but for
 * the annotations of ruby, whose text follows it for a screen reader and is
 * read there.
 */
const SILENT = new Set([
  "audio",
  "button",
  "canvas",
  "link",
  "rt",
  "rtc",
  "script",
  "style",
  "svg",
  "video",
]);

/**
 * Whether `element` is laid out in the page, by itself or as its children
 * alone, and visible, so that the candidate sees it.
 */
function isShown(element: Element): boolean {
  const { display, visibility } = getComputedStyle(element);
  return (
    visibility === "visible" &&
    (display === "contents" || element.getClientRects().length > 0)
  );
}

/**
 * What `element` shows of its children, in reading order: of closed details,
 * their summary, and of a component, what its slots hold, which it may place
 * otherwise than its children stand, as the headings of a table.
 */
function childrenShown(element: Element): Iterable<Node> {
  const slots = [...(element.shadowRoot?.querySelectorAll("slot") ?? [])];
  return slots.length > 0
    ? slots.flatMap((slot) => slot.assignedNodes())
    : element.matches("details:not([open])")
      ? element.querySelectorAll(":scope > summary")
      : element.childNodes;
}

/**
 * The `spoken` card presented at `shown`, an element that refers to a catalog,
 * while the card shows and holds none of `unplayable`, a selector of the files
 * the player cannot play: the card follows `shown`, or is among its last
 * children where `shown` holds its cards.
 */
function spokenCard(shown: Element, unplayable: string): Element | undefined {
  const cards: Element[] = [];
  for (
    let next = shown.nextElementSibling;
    next instanceof HTMLElement &&
    // The control of a glossary entry stands before the entry.
    (next.dataset["provatiaCard"] ?? next.dataset["support"]) !== undefined;
    next = next.nextElementSibling
  ) {
    cards.push(next);
  }
  cards.push(...shown.querySelectorAll(":scope > [data-provatia-card]"));
  return cards.find(
    (card) =>
      card.getAttribute("data-provatia-card") === "spoken" &&
      isShown(card) &&
      card.querySelector(unplayable) === null,
  );
}

/**
 * Whether read-aloud passes over `element`, of content `spoken` reads:
 * content that suppresses computer read-aloud or hides itself from assistive
 * technology, unless it is hidden as it suppresses screen readers alone,
 * MathML under the restriction `skip-math-equations`, a portable custom
 * interaction, whose content its sandboxed frame holds, a `spoken` card, which
 * is read in place of what refers to it, and what is not shown or holds no
 * text.
 */
function isPassedOver(element: Element, spoken: SpokenSettings): boolean {
  const suppressed = element.getAttribute("data-qti-suppress-tts");
  return (
    suppressed === "computer-read-aloud" ||
    suppressed === "all" ||
    (suppressed === null && element.ariaHidden === "true") ||
    (element.namespaceURI === MATHML_NAMESPACE &&
      element.localName === "math" &&
      spoken.restrictionTypes.includes("skip-math-equations")) ||
    element.localName === "provatia-portable-custom-interaction" ||
    element.getAttribute("data-provatia-card") === "spoken" ||
    SILENT.has(element.localName) ||
    !isShown(element)
  );
}

/** What an interaction shows before `choice`, the content of a slot of it. */
function labelBefore(choice: Element): string | null | undefined {
  return choice.assignedSlot
    ?.closest("label, li")
    ?.querySelector(".choice-label")?.textContent;
}

/** The slots of the choices an interaction shows, each in a control. */
const CHOICE_SLOT = /^(?:choice|source|target)-/;

/**
 * Whether `element` is laid out on lines of its own, or in the control of a
 * choice, which ends the text read before it and starts a block of its own.
 * Text for a screen reader alone, as the reading of ruby, belongs to the line
 * it is written in, though its position takes it out of that line.
 */
function isBlock(element: Element): boolean {
  if (element.classList.contains("qti-visually-hidden")) {
    return false;
  }
  return (
    CHOICE_SLOT.test(element.slot) ||
    !/^(?:inline|ruby|contents)/.test(getComputedStyle(element).display)
  );
}

/**
 * What is read in place of what `element` holds: the alternative text of an
 * image and of a formula, nothing for a line break, and the label content gives
 * a part of a line. The label of a block names it beside its text, and that of
 * a control, as of a highlight, or of an interaction is no part of the text.
 */
function alternativeOf(element: Element): string | undefined {
  if (element instanceof HTMLImageElement) {
    return element.alt;
  }
  if (element instanceof HTMLBRElement) {
    return "";
  }
  const isPartOfLine =
    element.shadowRoot === null &&
    !element.matches("[slot], [role=button]") &&
    !isBlock(element);
  const given =
    element.localName === "math"
      ? element.getAttribute("alttext")
      : isPartOfLine
        ? element.ariaLabel
        : null;
  return given === null || given.trim() === "" ? undefined : given;
}

/** The options of `element`, an inline choice, as said in `language`. */
function optionsOf(
  element: InteractionComponent,
  language: string | undefined,
): string {
  return [...element.interaction.children]
    .filter(({ localName }) => localName === "qti-inline-choice")
    .map((option) => textAlternativeOf(option, spokenIn(language)))
    .join(", ");
}

/**
 * The parts of the content of `roots` that read-aloud reads at the settings
 * of `spoken`, in reading order: the text of each block, apart where its
 * language changes, with what {@link alternativeOf} gives in place of a part of
 * it, the recording or the text of the `spoken` card of an element that refers
 * to a catalog in place of the element's text, unless the card holds a file of
 * `unplayable`, and none of what {@link isPassedOver} passes over. Of a
 * component, such as an interaction's, the content it shows from its own
 * children is read, and the options of its list.
 */
function readSegments(
  roots: readonly ParentNode[],
  spoken: SpokenSettings,
  unplayable = "[data-download]",
): ReadSegment[] {
  let segments: ReadSegment[] = [];
  let text = "";
  let textLanguage: string | undefined;
  const flush = () => {
    const part = text.replaceAll(/\s+/g, " ").trim();
    if (part !== "") {
      segments.push({ text: part, language: textLanguage });
    }
    text = "";
  };
  const add = (more: string, language: string | undefined) => {
    // A full stop after a word of another language goes with that word.
    if (language !== textLanguage && /[\p{L}\p{N}]/u.test(more)) {
      flush();
      textLanguage = language;
    }
    text += more;
  };
  /** What `reading`, in `language`, reads, apart from what was read before. */
  const apart = (language: string | undefined, reading: () => void) => {
    const before = { segments, text, textLanguage };
    [segments, text, textLanguage] = [[], "", language];
    reading();
    flush();
    const said = segments;
    ({ segments, text, textLanguage } = before);
    return said;
  };
  const read = (node: Node, around: string | undefined) => {
    if (node instanceof Text) {
      add(node.data, around);
      return;
    }
    if (!(node instanceof Element) || isPassedOver(node, spoken)) {
      return;
    }
    const language = node.hasAttribute("lang") ? languageOf(node) : around;
    const label = labelBefore(node);
    if (label) {
      flush();
      add(`${label} `, language);
    }
    const card = node.hasAttribute("data-catalog-idref")
      ? spokenCard(node, unplayable)
      : undefined;
    if (card !== undefined) {
      const recording = card.querySelector("audio");
      if (recording !== null) {
        flush();
        segments.push({ recording, shown: node });
      }
      for (const child of card.childNodes) {
        read(child, language);
      }
      return;
    }
    const alternative = alternativeOf(node);
    if (alternative !== undefined) {
      add(` ${alternative} `, language);
      return;
    }
    if (node.localName === "math") {
      add(` ${spokenIn(language).formula(node)} `, language);
      return;
    }
    if (node.localName === "sup" || node.localName === "sub") {
      const kind = node.localName;
      const script = apart(language, () => {
        for (const child of node.childNodes) {
          read(child, language);
        }
      });
      // In two languages, it is said to be a script with its first words.
      for (const [index, part] of script.entries()) {
        if ("recording" in part) {
          flush();
          segments.push(part);
        } else {
          const said =
            index === 0
              ? spokenIn(part.language).script(kind, part.text, text)
              : ` ${part.text}`;
          add(said, part.language);
        }
      }
      return;
    }
    // An empty one, as of messages still to come, breaks no line.
    const isOwnBlock = node.hasChildNodes() && isBlock(node);
    if (isOwnBlock && !label) {
      flush();
    }
    for (const child of childrenShown(node)) {
      read(child, language);
    }
    if (node.localName === "provatia-inline-choice-interaction") {
      add(optionsOf(node as InteractionComponent, language), language);
    }
    if (isOwnBlock) {
      flush();
    }
  };
  for (const root of roots) {
    const language = languageOf(root);
    for (const node of root instanceof Element ? [root] : root.childNodes) {
      read(node, language);
    }
    flush();
  }
  // After the scripts, since one of a single letter is said without brackets.
  return segments.map((segment) =>
    "text" in segment
      ? { ...segment, text: withNamedLetters(segment.text, segment.language) }
      : segment,
  );
}

/**
 * Plays `recording` from its start; resolves once it ends or `signal` aborts
 * it, which pauses it, and with `false` where it does not load or the browser
 * does not play it.
 */
function play(
  recording: HTMLAudioElement,
  signal: AbortSignal,
): Promise<boolean> {
  return new Promise((resolve) => {
    recording.addEventListener("ended", () => resolve(true), { signal });
    onUnloaded(recording, () => resolve(false), signal);
    signal.addEventListener("abort", () => {
      recording.pause();
      resolve(true);
    });
    recording.currentTime = 0;
    playMedia(recording).catch(() => resolve(false));
  });
}

/**
 * Reads the content of `roots` aloud in order, speaking each text with the
 * browser's speech synthesis at the settings of `element`, the `spoken` of a
 * PNP document, and playing each recording, or speaking the text it stands for
 * where it does not play; resolves once all are read or `signal` aborts the
 * reading, as its caller does at the end too. A text in a language that the
 * device has no voice for is not read in another: `onVoiceless` is told of it.
 */
export async function readAloud(
  roots: readonly ParentNode[],
  element: Element,
  signal: AbortSignal,
  onVoiceless: (language: string | undefined) => void,
): Promise<void> {
  const spoken = spokenSettings(element);
  const read = async (segments: readonly ReadSegment[]): Promise<void> => {
    for (const segment of segments) {
      if (signal.aborted) {
        return;
      }
      if ("text" in segment) {
        const { text, language } = segment;
        if (!(await speak(text, language, spoken, signal))) {
          onVoiceless(language);
        }
      } else if (!(await play(segment.recording, signal))) {
        await read(
          readSegments([segment.shown], spoken, "[data-download], audio"),
        );
      }
    }
  };
  await read(readSegments(roots, spoken));
}
