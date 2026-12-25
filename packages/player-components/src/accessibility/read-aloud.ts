import { MATHML_NAMESPACE } from "../content/content-document.js";
import { languageOf } from "./languages.js";
import { speak } from "./speech.js";
import { type SpokenSettings, spokenSettings } from "./spoken-settings.js";

/**
 * A part of content read aloud: a block's text, in the language of the
 * block, a BCP 47 language tag where the content gives one, which speech
 * synthesis speaks; or the recording of a `spoken` card, played as
 * authored.
 */
type ReadSegment =
  | { readonly text: string; readonly language: string | undefined }
  | { readonly recording: HTMLAudioElement };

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

/** What `element` shows of its children: of closed details, their summary. */
function childrenShown(element: Element): Iterable<Node> {
  return element.matches("details:not([open])")
    ? element.querySelectorAll(":scope > summary")
    : element.childNodes;
}

/**
 * The `spoken` card presented at `shown`, an element that refers to a catalog,
 * while the card shows and holds a recording or a text, and not a file the
 * player cannot play: the card follows `shown`, or is among its last children
 * where `shown` holds its cards.
 */
function spokenCard(shown: Element): Element | undefined {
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
      card.querySelector("[data-download]") === null,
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

/**
 * The options that `element`, the component of an inline choice, offers, which
 * it shows in a list of its own root, after the first, which is none.
 */
function optionsOf(element: Element): string {
  return element instanceof HTMLElement && element.shadowRoot !== null
    ? [...element.shadowRoot.querySelectorAll("option")]
        .slice(1)
        .map((option) => option.text)
        .join(", ")
    : "";
}

/**
 * The parts of the content of `roots` that read-aloud reads at the settings
 * of `spoken`, in reading order: the text of each block, in its language, with
 * what {@link alternativeOf} gives in place of a part of it, the recording or
 * the text of the `spoken` card of an element that refers to a catalog in place
 * of the element's text, and none of what {@link isPassedOver} passes over. Of
 * a component, such as an interaction's, the content it shows from its own
 * children is read, and the options of its list.
 */
function readSegments(
  roots: readonly ParentNode[],
  spoken: SpokenSettings,
): ReadSegment[] {
  const segments: ReadSegment[] = [];
  let text = "";
  const flush = (language: string | undefined) => {
    const block = text.replaceAll(/\s+/g, " ").trim();
    if (block !== "") {
      segments.push({ text: block, language });
    }
    text = "";
  };
  const read = (node: Node, language: string | undefined) => {
    if (node instanceof Text) {
      text += node.data;
      return;
    }
    if (!(node instanceof Element) || isPassedOver(node, spoken)) {
      return;
    }
    const card = node.hasAttribute("data-catalog-idref")
      ? spokenCard(node)
      : undefined;
    if (card !== undefined) {
      const recording = card.querySelector("audio");
      if (recording !== null) {
        flush(language);
        segments.push({ recording });
      }
      for (const child of card.childNodes) {
        read(child, language);
      }
      return;
    }
    const alternative = alternativeOf(node);
    if (alternative !== undefined) {
      text += ` ${alternative} `;
      return;
    }
    // An empty one, as of messages still to come, breaks no line.
    const isOwnBlock = node.hasChildNodes() && isBlock(node);
    if (isOwnBlock) {
      flush(language);
    }
    const own = isOwnBlock ? languageOf(node) : language;
    for (const child of childrenShown(node)) {
      read(child, own);
    }
    text += optionsOf(node);
    if (isOwnBlock) {
      flush(own);
    }
  };
  for (const root of roots) {
    const language = languageOf(root);
    for (const child of root.childNodes) {
      read(child, language);
    }
    flush(language);
  }
  return segments;
}

/**
 * Plays `recording` from its start; resolves once it ends, fails to play,
 * or `signal` aborts it, which pauses it.
 */
function play(recording: HTMLAudioElement, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const done = () => resolve();
    recording.addEventListener("ended", done, { once: true });
    recording.addEventListener("error", done, { once: true });
    signal.addEventListener(
      "abort",
      () => {
        recording.pause();
        resolve();
      },
      { once: true },
    );
    recording.currentTime = 0;
    // A recording the browser does not play is passed over, as the
    // reading goes on to the next part.
    recording.play().catch(done);
  });
}

/**
 * Reads the content of `roots` aloud in order, speaking each text with the
 * browser's speech synthesis at the settings of `element`, the `spoken` of a
 * PNP document, and playing each recording; resolves once all are read or
 * `signal` aborts the reading.
 */
export async function readAloud(
  roots: readonly ParentNode[],
  element: Element,
  signal: AbortSignal,
): Promise<void> {
  const spoken = spokenSettings(element);
  for (const segment of readSegments(roots, spoken)) {
    if (signal.aborted) {
      return;
    }
    await ("text" in segment
      ? speak(segment.text, segment.language, spoken, signal)
      : play(segment.recording, signal));
  }
}
