import type { ResponseId } from "@provatia/kernel-client";

import type { Locale } from "../locales/locale.js";
import { MATHML_NAMESPACE } from "./content-document.js";
import {
  copySupportAttributes,
  htmlElement,
  isHtmlSubsetElement,
  isInlineHtmlNamingNoFile,
  objectMedia,
  withSpokenAnnotations,
} from "./html-subset.js";
import { Loads } from "./loads.js";
import type { ResponseDeclaration } from "./response-declaration.js";
import { loadLaterSharedCss, namesLaterClass } from "./shared-css.js";

/**
 * The namespace of SSML 1.1, whose markup tells speech synthesis how to
 * speak the text it holds.
 */
const SSML_NAMESPACE = "http://www.w3.org/2001/10/synthesis";

/**
 * The rendering of MathML, once loaded with the font of formulas, without
 * which a root may be drawn smaller than what it holds: they load with the
 * first content that holds mathematics, which a first item seldom does.
 */
let mathml: typeof import("./mathml.js") | undefined;
let mathmlLoad: Promise<void> | undefined;

/**
 * Loads the rendering of MathML, once for all who ask while it loads. A load
 * that failed is begun again.
 */
function loadMathml(): Promise<void> {
  mathmlLoad ??= import("./mathml.js")
    .then(async (loaded) => {
      await loaded.loadFormulaFont();
      mathml = loaded;
    })
    .catch((error: unknown) => {
      mathmlLoad = undefined;
      throw error;
    });
  return mathmlLoad;
}

/** Whether `nodes`, or an element within them, are MathML. */
function holdsMathml(nodes: Iterable<Node>): boolean {
  return [...nodes].some(
    (node) =>
      node instanceof Element &&
      (node.namespaceURI === MATHML_NAMESPACE ||
        node.getElementsByTagNameNS(MATHML_NAMESPACE, "*").length > 0),
  );
}

/**
 * What a renderer is given besides the QTI element it renders: the base URL
 * asset URLs resolve against, the responses the item declares, the locale
 * of the interface strings, the rendering of the element's content or of
 * another element, and a way to wait for what the element needs, such as the
 * module of its component.
 *
 * @example
 * ```ts
 * import {
 *   Registry,
 *   defaultRegistry,
 *   type RenderContext,
 *   type ResponseId,
 * } from "@provatia/player-components";
 *
 * // Imports the module that defines <school-text-entry>.
 * declare function loadTextEntry(): Promise<unknown>;
 *
 * // Shows a text entry interaction as <school-text-entry>, told the base
 * // type of the response the interaction is bound to.
 * function textEntry(element: Element, context: RenderContext): HTMLElement {
 *   context.waitFor(loadTextEntry);
 *   const entry = document.createElement("school-text-entry");
 *   const identifier = (element.getAttribute("response-identifier") ??
 *     "") as ResponseId;
 *   entry.dataset["baseType"] =
 *     context.declarations.get(identifier)?.baseType ?? "string";
 *   return entry;
 * }
 *
 * const registry = new Registry(defaultRegistry);
 * registry.define("qti-text-entry-interaction", textEntry);
 * ```
 */
export interface RenderContext {
  /** The kernel's base URL, against which asset URLs in content resolve. */
  readonly base: URL;
  /** The responses the item declares, by identifier. */
  readonly declarations: ReadonlyMap<ResponseId, ResponseDeclaration>;
  /** The locale of the strings a component shows beside the content. */
  readonly locale: Locale;
  /**
   * Whether media that would start by itself waits for the candidate to play
   * it, as a support asks.
   */
  readonly holdsMedia: boolean;
  /**
   * Whether the item is looked back on, as in a review or by a marker: its
   * media starts by itself no more, and plays as often as anybody likes, by
   * the browser's controls.
   */
  readonly isReviewed: boolean;
  /**
   * The rendering of the children of `element`, but for those of
   * `skipped`, such as the prompt of an interaction that shows it apart.
   */
  renderChildren(
    element: Element,
    skipped?: readonly Element[],
  ): DocumentFragment;
  /**
   * The rendering of `element` by the registry, as the item body would
   * show it, such as an interaction's prompt by the renderer of
   * `qti-prompt`.
   */
  renderElement(element: Element): Node | undefined;
  /**
   * Calls `load`, and holds the content incomplete until what it gives
   * settles: the item renderer's update completes once that resolves. Where
   * it rejects, the update fails with its error, the item says that a part of
   * it did not load, and `load` is called again as the candidate asks for
   * that, or once the connection is back; what is rendered stays in its place
   * meanwhile. A component may wait so at any time, for a file as for a
   * module.
   */
  waitFor(load: () => Promise<unknown>): void;
}

/**
 * Renders one QTI element of item content as DOM nodes, or as nothing when
 * it returns `undefined`.
 */
export type Renderer = (
  element: Element,
  context: RenderContext,
) => Node | undefined;

/**
 * Item content, as a {@link Registry} renders it.
 */
export interface Rendering {
  /** The rendered nodes. */
  readonly content: DocumentFragment;
  /**
   * Resolves once all that the renderers have waited for so far has loaded,
   * and rejects with the error of the first that fails to.
   */
  readonly loaded: Promise<void>;
  /** Asks again for what failed to load. */
  loadAgain(): void;
}

/**
 * `media`, an audio or a video the player shows, followed by the control of
 * its volume in the words of `locale`, and, where it starts by itself
 * without the browser's controls, by the control that starts it where the
 * browser refuses to, or where it is held; and what loads the controls'
 * modules, which the code before the first item leaves out. Media that
 * `isHeld` holds never starts by itself, with the browser's controls either,
 * and media that `isReviewed` has those and starts by itself no more.
 */
export function withMediaControls(
  media: HTMLMediaElement,
  locale: Locale,
  isHeld = false,
  isReviewed = false,
): readonly [DocumentFragment, () => Promise<unknown>] {
  if (isReviewed) {
    media.controls = true;
    media.autoplay = media.loop = false;
  }
  const volume = document.createElement("provatia-volume-control");
  volume.media = media;
  volume.locale = locale;
  const shown = document.createDocumentFragment();
  shown.append(media, volume);
  const loadVolume = () => import("./volume-control.js");
  volume.startsAlone = media.autoplay;
  if (isHeld) {
    // The browser would start it before the control's module has loaded, and
    // the control knows by it that the media waits.
    media.autoplay = false;
  }
  if (!volume.startsAlone || media.controls) {
    return [shown, loadVolume];
  }
  const start = document.createElement("provatia-media-start");
  start.media = media;
  start.locale = locale;
  shown.append(start);
  return [shown, () => Promise.all([loadVolume(), import("./media-start.js")])];
}

/**
 * `rendered` in the component that gives it a region to scroll in where it is
 * wider than its column, if it is a table, a `pre`, or a formula, whose lines
 * do not break.
 */
function withRegion(
  rendered: Element,
  locale: Locale,
): HTMLElement | undefined {
  if (!["table", "pre", "math"].includes(rendered.localName)) {
    return undefined;
  }
  const wide = document.createElement("provatia-wide-content");
  // As an attribute, by which it is laid out from the first.
  wide.toggleAttribute(
    "inline",
    rendered.localName === "math" &&
      rendered.getAttribute("display") !== "block",
  );
  if (rendered.localName === "table") {
    wide.className = "provatia-grid";
  }
  wide.locale = locale;
  wide.append(rendered);
  return wide;
}

/**
 * Maps QTI element names to the renderers of their content. A MathML element is
 * rendered as that MathML element, and an SSML element as its content, since
 * its markup concerns speech alone; inside MathML or SSML, only elements of
 * MathML and SSML and the inline HTML that names no file are rendered
 * (INT-079). An element of the HTML subset without a renderer of its own is
 * rendered as that HTML element, except an `object` whose type is SVG or not an
 * image, audio, or video type, or whose URL is refused, which shows its
 * fallback content; an interaction without one shows its prompt only; any other
 * element is not rendered.
 *
 * @example
 * ```ts
 * import { Registry, defaultRegistry } from "@provatia/player-components";
 *
 * const registry = new Registry(defaultRegistry);
 * registry.define("qti-prompt", (element, context) => {
 *   const prompt = document.createElement("h2");
 *   prompt.append(context.renderChildren(element));
 *   return prompt;
 * });
 * ```
 */
export class Registry {
  readonly #renderers: Map<string, Renderer>;

  /** A registry with the renderers of `base`, if given. */
  constructor(base?: Registry) {
    this.#renderers = new Map(base === undefined ? [] : base.#renderers);
  }

  /**
   * Renders the QTI element `name` with `renderer` from now on.
   */
  define(name: string, renderer: Renderer): void {
    this.#renderers.set(name, renderer);
  }

  /**
   * The renderer of the QTI element `name`, if one is defined.
   *
   * @example
   * ```ts
   * import { Registry, defaultRegistry } from "@provatia/player-components";
   *
   * // Wraps the built-in rendering of choice interactions in a frame.
   * const builtIn = defaultRegistry.get("qti-choice-interaction");
   * const registry = new Registry(defaultRegistry);
   * registry.define("qti-choice-interaction", (element, context) => {
   *   const frame = document.createElement("div");
   *   const shown = builtIn?.(element, context);
   *   if (shown !== undefined) {
   *     frame.append(shown);
   *   }
   *   return frame;
   * });
   * ```
   */
  get(name: string): Renderer | undefined {
    return this.#renderers.get(name);
  }

  /**
   * The rendering of the item content `nodes`, with `base` for its URLs,
   * the response `declarations` of the item, and `locale` for the strings
   * its components show. `unloaded` hears of each thing the renderers wait
   * for that fails to load, also for content a component renders later. With
   * `holdsMedia`, media that would start by itself waits for the candidate;
   * with `isReviewed`, it is played back freely.
   */
  render(
    nodes: Iterable<Node>,
    base: URL,
    declarations: ReadonlyMap<ResponseId, ResponseDeclaration>,
    locale: Locale,
    unloaded: (error: unknown) => void,
    holdsMedia = false,
    isReviewed = false,
  ): Rendering {
    const loads = new Loads(unloaded);
    const context: RenderContext = {
      base,
      declarations,
      locale,
      holdsMedia,
      isReviewed,
      renderChildren: (element, skipped = []) =>
        this.#renderNodes(
          [...element.childNodes].filter(
            (child) => !(child instanceof Element && skipped.includes(child)),
          ),
          context,
        ),
      renderElement: (element) => this.#renderNode(element, context),
      waitFor: (load) => loads.waitFor(load),
    };
    const shown = [...nodes];
    // Asked for wherever the content holds MathML, though an interaction's
    // component renders its prompt only once its own code has loaded.
    if (mathml === undefined && holdsMathml(shown)) {
      loads.waitFor(loadMathml);
    }
    if (namesLaterClass(shown)) {
      loads.waitFor(loadLaterSharedCss);
    }
    return {
      content: this.#renderNodes(shown, context),
      get loaded() {
        return loads.loaded;
      },
      loadAgain: () => loads.loadAgain(),
    };
  }

  #renderNodes(
    nodes: Iterable<Node>,
    context: RenderContext,
  ): DocumentFragment {
    const fragment = document.createDocumentFragment();
    for (const node of nodes) {
      const rendered = this.#renderNode(node, context);
      if (rendered !== undefined) {
        fragment.append(rendered);
      }
    }
    return fragment;
  }

  /**
   * The rendering of `node`, which carries the attributes of an element of
   * content that concern the supports wherever the element is rendered as
   * one element; an audio or a video is followed by its controls, as
   * {@link withMediaControls} gives them, and what may be wider than its
   * column stands as {@link withRegion} gives it.
   */
  #renderNode(node: Node, context: RenderContext): Node | undefined {
    const rendered = this.#renderOwn(node, context);
    if (!(node instanceof Element && rendered instanceof Element)) {
      return rendered;
    }
    copySupportAttributes(node, rendered);
    if (!(rendered instanceof HTMLMediaElement)) {
      const wide = withRegion(rendered, context.locale);
      if (wide !== undefined) {
        context.waitFor(() => import("./wide-content.js"));
      }
      return wide ?? rendered;
    }
    const [shown, load] = withMediaControls(
      rendered,
      context.locale,
      context.holdsMedia,
      context.isReviewed,
    );
    context.waitFor(load);
    return shown;
  }

  #renderOwn(node: Node, context: RenderContext): Node | undefined {
    if (
      node.nodeType === Node.TEXT_NODE ||
      node.nodeType === Node.CDATA_SECTION_NODE
    ) {
      return document.createTextNode(node.textContent ?? "");
    }
    if (node.nodeType !== Node.ELEMENT_NODE) {
      return undefined;
    }
    const element = node as Element;
    if (element.namespaceURI === MATHML_NAMESPACE) {
      if (mathml !== undefined) {
        return mathml.mathElement(
          element,
          this.#renderEmbedded(element, context),
        );
      }
      // Holds the place of the expression until its rendering has loaded.
      const held = document.createElement("span");
      held.className = "provatia-awaited";
      context.waitFor(async () => {
        held.textContent = context.locale.strings.item.formulaLoading;
        try {
          await loadMathml();
        } catch (error) {
          // The item says that a part of it did not load.
          held.replaceChildren();
          throw error;
        }
        held.replaceWith(this.#renderNode(element, context) ?? "");
      });
      return held;
    }
    if (element.namespaceURI === SSML_NAMESPACE) {
      return this.#renderEmbedded(element, context);
    }
    const name = element.localName;
    const renderer = this.#renderers.get(name);
    if (renderer !== undefined) {
      return renderer(element, context);
    }
    if (name === "object") {
      return (
        objectMedia(element, context.base) ??
        this.#renderNodes(
          [...element.childNodes].filter(
            (child) =>
              !(child instanceof Element && child.localName === "param"),
          ),
          context,
        )
      );
    }
    if (isHtmlSubsetElement(name)) {
      const rendered = htmlElement(element, context.base);
      rendered.append(context.renderChildren(element));
      return name === "ruby" ? withSpokenAnnotations(rendered) : rendered;
    }
    if (name.endsWith("-interaction")) {
      return this.#renderNodes(
        [...element.children].filter(
          (child) => child.localName === "qti-prompt",
        ),
        context,
      );
    }
    return undefined;
  }

  /**
   * The rendering of the content of `element`, an element of MathML or
   * SSML: its text, its elements of MathML and SSML, and its QTI content
   * that is inline HTML naming no file (INT-079). Other elements are not
   * rendered.
   */
  #renderEmbedded(element: Element, context: RenderContext): DocumentFragment {
    return this.#renderNodes(
      [...element.childNodes].filter(
        (child) =>
          !(child instanceof Element) ||
          child.namespaceURI === MATHML_NAMESPACE ||
          child.namespaceURI === SSML_NAMESPACE ||
          isInlineHtmlNamingNoFile(child),
      ),
      context,
    );
  }
}
