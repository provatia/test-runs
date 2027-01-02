import { asError } from "@provatia/attempt-controller";
import type { CatalogCard } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css } from "lit";

import { childrenNamed, qtiElement } from "../content/content-document.js";
import { adoptable } from "../content/content-styles.js";
import { directionOf } from "../content/direction.js";
import { RenderingFailedEvent } from "../events.js";
import { loadedUrl, prepareMedia } from "../content/html-subset.js";
import { booleanAttribute } from "../interactions/boolean-attribute.js";
import type { Locale, SupportStrings } from "../locales/locale.js";
import { shippedWords } from "../locales/selection.js";
import { SUPPORT_WORDS } from "../locales/supports-words.js";
import { withMediaControls } from "../content/registry.js";
import { type ActiveSupports, computerRead } from "./active-supports.js";
import { declaredLanguage, isLanguage, languageOf } from "./languages.js";
import type { CardHost } from "./card-documents.js";
import type { PnpDocument } from "./pnp-document.js";

/**
 * The elements in whose children a browser shows no content: a column
 * group, any child of which but a column a table's layout treats as if it
 * had `display: none` (CSS 2.1, section 17.2.1, rule 1); and an audio and
 * a video, whose content "User agents should not show" (HTML Living
 * Standard, 4.8.8 "The video element" and 4.8.9 "The audio element").
 */
const UNSHOWN_CHILDREN = new Set(["colgroup", "audio", "video"]);

/**
 * The styles of a control of the player's that stands in content: the
 * element that holds it takes the font of the text around it and no other
 * property of the content's styles.
 */
const CONTROL_SHEETS = [
  FOCUS,
  BUTTON,
  css`
    :host {
      all: initial !important;
      color: var(--provatia-semantic-color-text-default) !important;
      font: inherit !important;
    }
    :host([hidden]) {
      display: none !important;
    }
    /* The words of a term and a file's name go on in the next line. */
    .provatia-button {
      display: inline-block;
      margin-inline: var(--provatia-semantic-space-gap-small);
      overflow-wrap: anywhere;
    }
  `,
].map(adoptable);

/**
 * An element that holds `nodes`, a control of the player's that stands in
 * content, in a shadow root of its own. No rule of the content's
 * stylesheets reaches what it holds, and none hides or moves the element,
 * since between a shadow root and the tree around its host, "for important
 * rules the declaration from the inner context wins" (CSS Cascading and
 * Inheritance Level 5, section 6.1).
 */
function guarded(...nodes: (Node | string)[]): HTMLElement {
  const host = document.createElement("span");
  const root = host.attachShadow({ mode: "open" });
  root.adoptedStyleSheets = CONTROL_SHEETS;
  root.append(...nodes);
  return host;
}

/** What presenting the cards of a document needs besides the cards. */
export interface CardContext {
  /** Renders the content of a card, whose URLs resolve against `base`. */
  readonly render: (content: Iterable<Node>, base: URL) => Node;
  /** The kernel's base URL, against which the URLs of a card resolve. */
  readonly base: URL;
  /** The locale of the strings shown with the cards. */
  readonly locale: Locale;
  /** The candidate's PNP document, which gives the language of a support. */
  readonly document: PnpDocument;
  /** The names of the supports, which name the notes of their cards. */
  readonly supportNames: Readonly<Record<string, string>>;
  /** The words beside the content of a card. */
  readonly words: SupportStrings["cards"];
}

/**
 * What presenting the cards of `host` with `render` needs, once the names of
 * the supports have loaded; nothing without a base URL.
 */
export async function cardContext(
  host: CardHost,
  render: CardContext["render"],
): Promise<CardContext | undefined> {
  const { base, locale, supports } = host;
  if (base === undefined) {
    return undefined;
  }
  const { cards, ...supportNames } = await shippedWords(
    locale,
    "supports",
    SUPPORT_WORDS,
  );
  return {
    render,
    base: new URL(base),
    locale,
    document: supports.document,
    supportNames,
    words: cards,
  };
}

/**
 * A card presented at an element that refers to its catalog, which shows
 * while its support is on.
 */
export interface CardPresentation {
  /** Shows the card while `supports` turns its support on, else hides it. */
  show(supports: ActiveSupports): void;
}

/**
 * Whether long descriptions show on screen too, and not to assistive
 * technology alone: where the `hide-visually` of the PNP document's
 * `long-description`, an `xs:boolean` of which whitespace is no part (XML
 * Schema Part 2, sections 3.2.2 and 4.3.6), is false. It is true by default
 * (AccessForAll PNP 3.0 information model, 5.14.1).
 */
function isShownOnScreen({ document }: ActiveSupports): boolean {
  const hidden = document.elements
    .get("long-description")
    ?.getAttribute("hide-visually")
    ?.trim();
  return hidden === "false" || hidden === "0";
}

/**
 * The element of `card` that holds the content the player presents at
 * `shown`, as `specs/player/accessibility` "Card entry by language" and "Card
 * entry by reading type" choose it: the card itself, without entries; else,
 * of those for the candidate's reading type, its entry in the language
 * `document` gives a support in a language, or else in the language of
 * `shown`, as one that declares none is; else its entry marked `default`; else
 * none.
 */
function chosenContent(
  card: Element,
  support: string,
  shown: Element,
  document: PnpDocument,
): Element | undefined {
  const entries = childrenNamed(card, "qti-card-entry");
  if (entries.length === 0) {
    return card;
  }
  const assigned = document.elements.get(support);
  const isAskedInLanguage =
    support === "sign-language" || support === "keyword-translation";
  const language = isAskedInLanguage
    ? assigned && declaredLanguage(assigned)
    : languageOf(shown);
  const readingType =
    computerRead(document) === undefined
      ? "screen-reader"
      : "computer-read-aloud";
  const candidates = entries.filter(
    (entry) =>
      support !== "spoken" ||
      (entry.getAttribute("data-reading-type") ?? readingType) === readingType,
  );
  return (
    candidates.find((entry) => {
      const declared = declaredLanguage(entry) ?? declaredLanguage(card);
      return declared === undefined
        ? !isAskedInLanguage
        : language !== undefined && isLanguage(declared, language);
    }) ?? candidates.find((entry) => booleanAttribute(entry, "default"))
  );
}

/**
 * The media element `kind` playing the files of `hrefs`, each a source of
 * its media type for the browser to choose from, with the controls of
 * playback.
 */
function mediaOf(
  kind: "audio" | "video",
  hrefs: readonly Element[],
  base: URL,
): HTMLMediaElement {
  const media = document.createElement(kind);
  for (const href of hrefs) {
    const url = loadedUrl(href.textContent.trim(), base);
    if (url !== undefined) {
      const source = document.createElement("source");
      source.src = url;
      source.type = href.getAttribute("mime-type") ?? "";
      media.append(source);
    }
  }
  media.controls = true;
  prepareMedia(media);
  return media;
}

/** The download of a card's file that the kernel refused, by its status. */
class CardDownloadError extends Error {
  override readonly name = "CardDownloadError";

  constructor(status: number) {
    super(
      `the kernel refused the card's file with the status ${String(status)}`,
    );
  }
}

/**
 * Downloads the file at `url`, named `name`, from an address of the page's
 * own, so that no browsing context opens and the candidate stays in the
 * attempt. Rejects with a `CardDownloadError` when the kernel does not
 * return the file, as once the grant of its URL has expired, so that no
 * error body is saved under the file's name.
 */
async function download(url: string, name: string): Promise<void> {
  const response = await fetch(url, { mode: "cors" });
  if (!response.ok) {
    throw new CardDownloadError(response.status);
  }
  const address = URL.createObjectURL(await response.blob());
  const anchor = document.createElement("a");
  anchor.href = address;
  anchor.download = name;
  anchor.click();
  URL.revokeObjectURL(address);
}

/**
 * The name of the file at the end of `path`, a URL's path, its
 * percent-encoded octets decoded where they are UTF-8.
 */
function fileName(path: string): string {
  const name = path.split("/").at(-1) ?? "";
  try {
    return decodeURIComponent(name);
  } catch {
    return name;
  }
}

/**
 * The presentation of the files of `hrefs`, `qti-file-href` elements of a
 * card, at `shown`: an image of the first of an image type, with the
 * alternative text of `shown` where it is an image; an audio or a video
 * playing those of an audio or a video type, the browser choosing among
 * them; and otherwise a control that downloads the first, beside a status
 * that tells the candidate when the download fails, which a
 * `RenderingFailedEvent` reports to the host.
 */
function filesOf(
  hrefs: readonly Element[],
  shown: Element,
  context: CardContext,
): Node | undefined {
  const [first] = hrefs;
  if (first === undefined) {
    return undefined;
  }
  const kindOf = (href: Element) =>
    (href.getAttribute("mime-type") ?? "").split("/")[0];
  const images = hrefs.filter((href) => kindOf(href) === "image");
  const [image] = images;
  if (image !== undefined) {
    const url = loadedUrl(image.textContent.trim(), context.base);
    const img = document.createElement("img");
    img.alt = shown instanceof HTMLImageElement ? shown.alt : "";
    if (url !== undefined) {
      img.src = url;
    }
    return img;
  }
  for (const kind of ["video", "audio"] as const) {
    const playing = hrefs.filter((href) => kindOf(href) === kind);
    if (playing.length > 0) {
      const [shown, load] = withMediaControls(
        mediaOf(kind, playing, context.base),
        context.locale,
      );
      // A control whose module does not load stays empty, and the card's
      // media plays at the browser's own volume.
      void load().catch(() => undefined);
      return shown;
    }
  }
  const url = loadedUrl(first.textContent.trim(), context.base);
  if (url === undefined) {
    return undefined;
  }
  const name = fileName(new URL(url).pathname);
  const { language } = context.locale;
  const button = document.createElement("button");
  button.type = "button";
  button.className = "provatia-button";
  button.lang = language;
  button.dir = "auto";
  button.textContent = context.words.download(name);
  const status = document.createElement("span");
  status.role = "status";
  status.lang = language;
  status.dir = "auto";
  const control = guarded(button, " ", status);
  // Renewed here with the item's asset URLs.
  control.dataset["download"] = url;
  button.addEventListener("click", () => {
    status.textContent = "";
    // A download that fails leaves the candidate the control to ask again,
    // and the attempt as it was.
    download(control.dataset["download"] ?? url, name).catch(
      (error: unknown) => {
        status.textContent = context.words.downloadFailed(name);
        control.dispatchEvent(new RenderingFailedEvent(asError(error)));
      },
    );
  });
  return control;
}

/**
 * The content of `resources`, a card or a card entry, as shown at
 * `shown`: its `qti-html-content` rendered by the registry, and its files,
 * in the language the content, the entry, or the card declares, and the
 * direction of that language, or else in those of `shown`, which it need not
 * stand in.
 */
function contentOf(
  resources: Element,
  card: Element,
  shown: HTMLElement,
  context: CardContext,
): HTMLElement {
  const container = document.createElement("div");
  const [html] = childrenNamed(resources, "qti-html-content");
  const language =
    (html === undefined ? undefined : declaredLanguage(html)) ??
    declaredLanguage(resources) ??
    declaredLanguage(card);
  container.lang = language ?? languageOf(shown) ?? "";
  container.dir = language ? directionOf(language) : shown.dir;
  if (html !== undefined) {
    container.append(context.render(html.childNodes, context.base));
  }
  const files = filesOf(
    childrenNamed(resources, "qti-file-href"),
    shown,
    context,
  );
  if (files !== undefined) {
    container.append(files);
  }
  return container;
}

/**
 * Whether the element `shown` holds the cards presented at it as its last
 * children, rather than having them follow it: the content of a choice,
 * which a component shows through a slot, an item or stimulus body, and a
 * table's cell, after which nothing but a cell may stand.
 */
function holdsCards(shown: Element): boolean {
  return (
    shown.slot !== "" ||
    shown instanceof HTMLTableCellElement ||
    shown.getAttribute("part") === "body" ||
    shown.classList.contains("qti-stimulus-body")
  );
}

/**
 * The element that the cards presented at `shown` follow, where `shown`
 * does not hold them: the element around it whose other children a
 * browser does not show, such as the column group of a column or the
 * video of a text track, and otherwise `shown` itself.
 */
function cardsFollow(shown: HTMLElement): HTMLElement {
  const parent = shown.parentElement;
  return parent !== null && UNSHOWN_CHILDREN.has(parent.localName)
    ? parent
    : shown;
}

/**
 * The text of `shown`, a term, without the annotations of a ruby in it, whose
 * text follows the ruby for a screen reader and is taken there.
 */
function termOf(shown: HTMLElement): string {
  const texts = document.createNodeIterator(shown, NodeFilter.SHOW_TEXT);
  let term = "";
  for (let text = texts.nextNode(); text !== null; text = texts.nextNode()) {
    const annotation = text.parentElement?.closest("rp, rt, rtc");
    // The ruby around a term that is an annotation itself is not in it.
    if (!shown.contains(annotation?.closest("ruby") ?? null)) {
      term += text.textContent ?? "";
    }
  }
  return term.replaceAll(/\s+/g, " ").trim();
}

/**
 * Presents `card`, of `support`, at `shown`, adding what is to be inserted
 * there to `nodes`: a long description as the description of `shown` to
 * assistive technology, shown after it only where the PNP document gives
 * `hide-visually` false; a glossary entry as a control that shows the
 * definition; and any other card as a note after `shown`. A card holding
 * entries none of which `shown` selects presents nothing.
 */
function presentCard(
  card: Element,
  shown: HTMLElement,
  nodes: HTMLElement[],
  context: CardContext,
): CardPresentation | undefined {
  const support = card.getAttribute("support") ?? "";
  const resources = chosenContent(card, support, shown, context.document);
  if (resources === undefined) {
    return undefined;
  }
  const content = contentOf(resources, card, shown, context);
  if (support === "long-description") {
    content.dataset["provatiaCard"] = support;
    const described = shown.ariaDescribedByElements ?? [];
    nodes.push(content);
    return {
      show: (supports) => {
        const isOn = supports.names.has(support);
        shown.ariaDescribedByElements = isOn
          ? [...described, content]
          : described;
        content.hidden = !isOn || !isShownOnScreen(supports);
      },
    };
  }
  if (support === "glossary-on-screen") {
    content.dataset["provatiaCard"] = support;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "provatia-button";
    // The term keeps the language of the content, within a label in the
    // locale's (WCAG 2.2 success criterion 3.1.2), and the direction of it.
    const term = document.createElement("bdi");
    term.textContent = termOf(shown);
    term.lang = languageOf(shown) ?? "";
    if (term.lang) {
      term.dir = directionOf(term.lang);
    }
    button.append(...context.words.glossary(term));
    button.lang = context.locale.language;
    button.dir = "auto";
    button.ariaExpanded = "false";
    button.ariaControlsElements = [content];
    content.hidden = true;
    button.addEventListener("click", () => {
      const isOpen = button.ariaExpanded !== "true";
      button.ariaExpanded = String(isOpen);
      content.hidden = !isOpen;
    });
    const control = guarded(button);
    control.dataset["support"] = support;
    nodes.push(control, content);
    return {
      show: (supports) => {
        control.hidden = !supports.names.has(support);
        if (control.hidden) {
          button.ariaExpanded = "false";
          content.hidden = true;
        }
      },
    };
  }
  // The note is named in the locale's language, and holds the card's
  // content in the content's.
  const note = document.createElement("div");
  note.dataset["provatiaCard"] = support;
  note.role = "note";
  // A custom support, which no component applies, has the name of the card.
  note.ariaLabel = context.supportNames[support] ?? support;
  note.lang = context.locale.language;
  note.append(content);
  nodes.push(note);
  return {
    show: (supports) => {
      note.hidden = !supports.names.has(support);
    },
  };
}

/**
 * Presents in `root`, at each element that refers to a catalog by
 * `data-catalog-idref`, the cards of `cards` that catalog holds, in their
 * order, as the last children of an element that holds them and
 * otherwise after the element, or after the column group of a column and
 * the audio or video of a source or text track; the cards that follow one
 * element come in the document order of the elements presenting them. Each
 * card shows while its support is on, once `show` of its presentation is
 * called. The cards are those of one document of an item view, whose
 * content `root` holds.
 */
export function presentCards(
  root: ParentNode,
  cards: readonly CatalogCard[],
  context: CardContext,
): CardPresentation[] {
  if (cards.length === 0) {
    return [];
  }
  // A malformed card is refused before any is inserted.
  const parsed = cards.map(({ catalog, card }) => ({
    catalog,
    card: qtiElement(card, "qti-card", "a catalog card"),
  }));
  // The last card node inserted after each element that cards follow.
  const lastAfter = new Map<HTMLElement, HTMLElement>();
  return [
    ...root.querySelectorAll<HTMLElement>("[data-catalog-idref]"),
  ].flatMap((shown) => {
    const followed = cardsFollow(shown);
    const insert = holdsCards(shown)
      ? (node: HTMLElement) => shown.append(node)
      : (node: HTMLElement) => {
          (lastAfter.get(followed) ?? followed).after(node);
          lastAfter.set(followed, node);
        };
    // Inserted once all are made, as a term is the text of `shown` alone.
    const nodes: HTMLElement[] = [];
    const presentations = parsed
      .filter(({ catalog }) => catalog === shown.dataset["catalogIdref"])
      .flatMap(({ card }) => {
        const presentation = presentCard(card, shown, nodes, context);
        return presentation === undefined ? [] : [presentation];
      });
    nodes.forEach(insert);
    return presentations;
  });
}
