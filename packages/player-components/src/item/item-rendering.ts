import type { ItemView } from "@provatia/kernel-client";
import { LitElement } from "lit";

import type { CardRoot } from "../accessibility/card-documents.js";
import { renewAssets, withoutGrants } from "../content/content-changes.js";
import { isolated, qtiElement } from "../content/content-document.js";
import { contentStylesheets } from "../content/content-stylesheets.js";
import { feedbackSection } from "../content/feedback-section.js";
import {
  copyGlobalAttributes,
  copyLanguage,
  copySupportAttributes,
} from "../content/html-subset.js";
import type {
  InteractionComponent,
  PortableCustomInteractionComponent,
} from "../interactions/renderer.js";
import type { Locale } from "../locales/locale.js";
import type { Registry } from "../content/registry.js";
import { responseDeclarations } from "../content/response-declaration.js";

/** The part showing an item's modal feedback, as {@link feedbackPart} builds it. */
export interface FeedbackPart {
  readonly part: HTMLElement;
  /** The root of each feedback it holds. */
  readonly roots: readonly ShadowRoot[];
  /** Settles once each of its stylesheets has loaded or failed to. */
  readonly styled: Promise<unknown>;
  /** Settles once the modules it waits for have loaded, or one fails to. */
  readonly loaded: Promise<unknown>;
}

/**
 * The region of a shared stimulus, which an item that references the same
 * stimulus at the same place keeps, as it plays.
 */
export interface StimulusRegion {
  /** The stimulus's markup without the grants of its asset URLs. */
  readonly content: string;
  /** A section with a shadow root of its own. */
  readonly region: HTMLElement;
  /** That shadow root. */
  readonly root: ShadowRoot;
  /** Settles once each of its stylesheets has loaded or failed to. */
  readonly styled: Promise<unknown>;
  /** Settles once the modules it waits for have loaded, or one fails to. */
  readonly loaded: Promise<unknown>;
  /** Whether a module it waits for has failed to load. */
  readonly isUnloaded: () => boolean;
}

/** What the item renderer shows. */
export interface ItemRendering {
  /**
   * The section of the item's body, with a shadow root of its own, as
   * {@link bodySection} builds it.
   */
  readonly body: HTMLElement | undefined;
  /** The language of the item's body, as the body or the item declares it. */
  readonly language: string | undefined;
  /** The item's title, by which the candidate knows it. */
  readonly title: string | undefined;
  /** The regions of the shared stimuli. */
  readonly stimuli: readonly StimulusRegion[];
  /** The rubric blocks, each with a shadow root of its own. */
  readonly rubricBlocks: readonly HTMLElement[];
  /**
   * Whether the item as presented holds modal feedback, and the part
   * `feedback` that shows it, built at the first call to `part`: only a
   * read-only item shows it itself, after its body. `shown` is the part once built.
   */
  readonly modalFeedback: {
    readonly isHeld: boolean;
    readonly part: () => FeedbackPart;
    readonly shown: () => FeedbackPart | undefined;
  };
  /** The components of the item's interactions. */
  readonly interactions: readonly InteractionComponent[];
  /**
   * Settles once the modules that the renderers of the item, its stimuli, and
   * its rubric blocks wait for have loaded,
   * rejecting with the error of the first that fails to.
   */
  readonly loaded: Promise<unknown>;
  /**
   * Settles once every stylesheet of the item, its stimuli, and its rubric
   * blocks has loaded or failed to.
   */
  readonly styled: Promise<unknown>;
}

/** What the item renderer shows before it has markup and a base URL. */
export const NOTHING_SHOWN: ItemRendering = {
  body: undefined,
  language: undefined,
  title: undefined,
  stimuli: [],
  rubricBlocks: [],
  modalFeedback: {
    isHeld: false,
    part: () => {
      throw new Error("the item holds no modal feedback");
    },
    shown: () => undefined,
  },
  interactions: [],
  loaded: Promise.resolve(),
  styled: Promise.resolve(),
};

/**
 * The region of the stimulus whose markup is `markup`, rendered by
 * `registry` with `base` for its URLs: a section labelled by the
 * stimulus's title, in the language it declares, whose stylesheets apply
 * to it alone, holding the stimulus body with the classes, `id`,
 * language, and ARIA attributes the body declares.
 */
function stimulusRegion(
  markup: string,
  registry: Registry,
  base: URL,
  locale: Locale,
): StimulusRegion {
  const stimulus = qtiElement(
    markup,
    "qti-assessment-stimulus",
    "a stimulus's markup",
  );
  const body = [...stimulus.children].find(
    (child) => child.localName === "qti-stimulus-body",
  );
  const { links, applied } = contentStylesheets([stimulus], base);
  const region = document.createElement("section");
  region.setAttribute("part", "stimulus");
  region.setAttribute("aria-label", stimulus.getAttribute("title") ?? "");
  copyLanguage(stimulus, region);
  const content = document.createElement("div");
  content.className =
    `qti-stimulus-body ${body?.getAttribute("class") ?? ""}`.trim();
  let loaded = Promise.resolve();
  if (body !== undefined) {
    copyGlobalAttributes(body, content);
    copySupportAttributes(body, content);
    const rendering = registry.render(body.childNodes, base, new Map(), locale);
    content.append(rendering.content);
    ({ loaded } = rendering);
  }
  const root = isolated(region, links, content);
  let isUnloaded = false;
  loaded.catch(() => {
    isUnloaded = true;
  });
  return {
    content: withoutGrants(markup),
    region,
    root,
    styled: applied,
    loaded,
    isUnloaded: () => isUnloaded,
  };
}

/**
 * Whether `shown`, a region of the same stimulus, stays: unless something of
 * it did not load, which rendering it again asks for, but not where its
 * recording has begun, which would begin again.
 */
function stays({ isUnloaded, root }: StimulusRegion): boolean {
  return (
    !isUnloaded() ||
    [...root.querySelectorAll<HTMLMediaElement>("audio, video")].some(
      ({ currentTime, paused }) => currentTime > 0 || !paused,
    )
  );
}

/**
 * The rubric block whose markup is `markup`, rendered by `registry` with
 * `base` for its URLs and `locale` for the strings its components show, in
 * a shadow root of its own, which the stylesheets it declares style: the
 * rubric blocks the kernel returns are those of the test around the item,
 * which the item's stylesheets do not style.
 */
function rubricBlock(
  markup: string,
  registry: Registry,
  base: URL,
  locale: Locale,
): { region: HTMLElement; styled: Promise<unknown>; loaded: Promise<unknown> } {
  const block = qtiElement(
    markup,
    "qti-rubric-block",
    "a rubric block's markup",
  );
  const { links, applied } = contentStylesheets([block], base);
  const region = document.createElement("div");
  const { content, loaded } = registry.render([block], base, new Map(), locale);
  isolated(region, links, content);
  return { region, styled: applied, loaded };
}

/**
 * The section showing `rendered`, the rendering of `body`, the
 * `qti-item-body` of `item`: a region labelled by the item's title, in the
 * item's language, whose shadow root holds the item's stylesheets `links`
 * and the body, with the classes, `id`, language, direction, ARIA
 * attributes, and support attributes the body declares, as a stimulus
 * body has. The item's stylesheets then apply to its content and not to
 * the item renderer's own controls.
 */
function bodySection(
  item: Element,
  body: Element,
  rendered: DocumentFragment,
  links: readonly HTMLLinkElement[],
): HTMLElement {
  const section = document.createElement("section");
  section.setAttribute("part", "body");
  const language = item.getAttribute("xml:lang");
  if (language !== null) {
    section.lang = language;
  }
  const title = item.getAttribute("title");
  if (title !== null) {
    section.setAttribute("aria-label", title);
  }
  const content = document.createElement("div");
  content.className =
    `qti-item-body ${body.getAttribute("class") ?? ""}`.trim();
  copyGlobalAttributes(body, content);
  content.append(rendered);
  copySupportAttributes(body, content);
  isolated(section, links, content);
  return section;
}

/**
 * The part `feedback` showing `feedback`, the `qti-modal-feedback`
 * elements of `item`, rendered by `registry` with `base` for its URLs.
 */
function feedbackPart(
  item: Element,
  feedback: readonly Element[],
  registry: Registry,
  base: URL,
  locale: Locale,
): FeedbackPart {
  const sections = feedback.map((shown) =>
    feedbackSection(shown, registry, base, locale, item),
  );
  const part = document.createElement("div");
  part.setAttribute("part", "feedback");
  copyLanguage(item, part);
  part.append(...sections.map(({ host }) => host));
  return {
    part,
    roots: sections.map(({ root }) => root),
    styled: Promise.all(sections.map(({ styled }) => styled)),
    loaded: Promise.all(sections.map(({ loaded }) => loaded)),
  };
}

/**
 * The rendering of the item `markup` with its `stimuli` and
 * `rubricBlocks`, by `registry` with `base` for its URLs. A region of
 * `kept`, which the same registry, URL, and locale rendered, {@link stays} where
 * the item references the same stimulus at its place, with the grant of
 * `stimuli` for what it has still to load, so that its media plays on.
 * Throws an `InvalidItemMarkupError` for markup it cannot show.
 */
export function renderItem(
  markup: string,
  stimuli: ItemView["stimuli"],
  rubricBlocks: readonly string[],
  registry: Registry,
  base: URL,
  locale: Locale,
  kept: readonly StimulusRegion[],
): ItemRendering {
  const item = qtiElement(markup, "qti-assessment-item", "the markup");
  const declarations = responseDeclarations(item);
  const stylesheets = contentStylesheets([item], base);
  const regions = stimuli.map((stimulus, index) => {
    const shown = kept[index];
    if (shown?.content !== withoutGrants(stimulus.markup) || !stays(shown)) {
      return stimulusRegion(stimulus.markup, registry, base, locale);
    }
    renewAssets(shown.root, stimulus.markup);
    return shown;
  });
  const blocks = rubricBlocks.map((block) =>
    rubricBlock(block, registry, base, locale),
  );
  const feedback = [...item.children].filter(
    (child) => child.localName === "qti-modal-feedback",
  );
  let feedbackShown: FeedbackPart | undefined;
  const shown = {
    title: item.getAttribute("title") ?? undefined,
    stimuli: regions,
    rubricBlocks: blocks.map((block) => block.region),
    modalFeedback: {
      isHeld: feedback.length > 0,
      part: () =>
        (feedbackShown ??= feedbackPart(
          item,
          feedback,
          registry,
          base,
          locale,
        )),
      shown: () => feedbackShown,
    },
    styled: Promise.all([
      stylesheets.applied,
      ...[...regions, ...blocks].map((region) => region.styled),
    ]),
    loaded: Promise.all(
      [...regions.filter(({ isUnloaded }) => !isUnloaded()), ...blocks].map(
        ({ loaded }) => loaded,
      ),
    ),
  };
  const body = [...item.children].find(
    (child) => child.localName === "qti-item-body",
  );
  if (body === undefined) {
    return { ...NOTHING_SHOWN, ...shown };
  }
  const { content, loaded } = registry.render(
    body.childNodes,
    base,
    declarations,
    locale,
  );
  const interactions = [
    ...content.querySelectorAll<InteractionComponent>(
      "[data-response-identifier]",
    ),
  ];
  return {
    ...shown,
    body: bodySection(item, body, content, stylesheets.links),
    language:
      body.getAttribute("xml:lang") ??
      body.getAttribute("lang") ??
      item.getAttribute("xml:lang") ??
      undefined,
    interactions,
    loaded: Promise.all([shown.loaded, loaded]),
  };
}

/**
 * The roots of the item's body and modal feedback, of each stimulus, and
 * of each rubric block `rendering` shows, with their documents.
 */
export function cardDocuments(rendering: ItemRendering): CardRoot[] {
  return [
    [rendering.body?.shadowRoot, { kind: "item" }],
    ...(rendering.modalFeedback.shown()?.roots ?? []).map((root): CardRoot => [
      root,
      { kind: "item" },
    ]),
    ...rendering.stimuli.map(({ root }, index): CardRoot => [
      root,
      { kind: "stimulus", index },
    ]),
    ...rendering.rubricBlocks.map((block, index): CardRoot => [
      block.shadowRoot,
      { kind: "rubric_block", index },
    ]),
  ];
}

/**
 * The shadow roots of the body, modal feedback, stimuli, and rubric blocks
 * `rendering` shows, each of which holds content of its own.
 */
export function contentRoots(rendering: ItemRendering): ShadowRoot[] {
  return cardDocuments(rendering)
    .map(([root]) => root)
    .filter((root) => root instanceof ShadowRoot);
}

/**
 * Resolves once the component of each interaction `rendering` shows is
 * defined and rendered, which renders the interaction's content as its
 * own children.
 */
export async function componentsRendered(
  rendering: ItemRendering,
): Promise<void> {
  await Promise.all(
    rendering.interactions.map(async (component) => {
      await customElements.whenDefined(component.localName);
      if (component instanceof LitElement) {
        await component.updateComplete;
      }
    }),
  );
}

/**
 * The components of the portable custom interactions `rendering` shows,
 * which the contract of {@link PortableCustomInteractionComponent} gives
 * more than any interaction's.
 */
export function portableComponents(
  rendering: ItemRendering,
): PortableCustomInteractionComponent[] {
  return rendering.interactions.filter(
    (component): component is PortableCustomInteractionComponent =>
      component.interaction.localName === "qti-portable-custom-interaction",
  );
}

/**
 * Those of the {@link portableComponents} of `rendering` that run in a frame,
 * as the player's own recording interaction does not.
 */
export function framedComponents(
  rendering: ItemRendering,
): PortableCustomInteractionComponent[] {
  return portableComponents(rendering).filter(
    ({ localName }) => localName === "provatia-portable-custom-interaction",
  );
}
