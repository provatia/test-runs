import { declaredLanguage } from "../accessibility/languages.js";
import { copyGlobalAttributes } from "../content/html-subset.js";
import { interactionRenderer } from "../interactions/renderer.js";
import {
  Registry,
  type RenderContext,
  type Renderer,
} from "../content/registry.js";

/**
 * A `tagName` element that shows the QTI element `source`, for which HTML has
 * none, and holds `content`: of the class named as the QTI element and those it
 * declares, with its global attributes.
 */
function containerOf(
  tagName: "div" | "span",
  source: Element,
  ...content: readonly Node[]
): HTMLElement {
  const container = document.createElement(tagName);
  container.className =
    `${source.localName} ${source.getAttribute("class") ?? ""}`.trim();
  copyGlobalAttributes(source, container);
  container.append(...content);
  return container;
}

/** A renderer that shows each element as {@link containerOf} does. */
function container(tagName: "div" | "span"): Renderer {
  return (element, context) =>
    containerOf(tagName, element, context.renderChildren(element));
}

/**
 * The body of an item or a stimulus. Where that states a language and the body
 * `auto` alone, the body has the direction of the region around it, which is
 * that of the language (INT-139).
 */
function body(element: Element, context: RenderContext): HTMLElement {
  const shown = containerOf("div", element, context.renderChildren(element));
  const holder = element.parentElement;
  if (shown.dir === "auto" && holder && declaredLanguage(holder)) {
    shown.removeAttribute("dir");
  }
  return shown;
}

/**
 * The span that shows `element`, a hottext or a gap, and holds `content`: it
 * carries the element's identifier as `data-choice-identifier`, by which the
 * interaction's component makes the hottext selectable, or fills the gap with
 * the choice the candidate places in it.
 */
function chosen(element: Element, ...content: readonly Node[]): HTMLElement {
  const shown = containerOf("span", element, ...content);
  shown.dataset["choiceIdentifier"] = element.getAttribute("identifier") ?? "";
  return shown;
}

/**
 * A position object stage, as its position object interactions, each of
 * whose components shows the stage's image with the interaction's object
 * over it; the image is not shown apart from them.
 */
function positionObjectStage(
  element: Element,
  context: RenderContext,
): HTMLElement {
  const others = [...element.children].filter(
    (child) => child.localName !== "qti-position-object-interaction",
  );
  return containerOf("div", element, context.renderChildren(element, others));
}

/**
 * The content of a `qti-content-body`, which wraps the content of rubric
 * blocks, feedback, and template blocks without a presentation of its own.
 */
function contentBody(element: Element, context: RenderContext): Node {
  return context.renderChildren(element);
}

/** A feedback of an item or a test: its title, as a heading, and its content. */
function feedback(element: Element, context: RenderContext): HTMLElement {
  const section = document.createElement("section");
  section.className = element.localName;
  const title = element.getAttribute("title");
  if (title !== null) {
    const heading = document.createElement("h2");
    heading.textContent = title;
    section.append(heading);
  }
  section.append(context.renderChildren(element));
  return section;
}

/** Imports the module of the component of portable custom interactions. */
function loadPortableCustomInteraction(): Promise<unknown> {
  return import("../interactions/portable-custom/portable-custom-interaction.js");
}

/**
 * The type identifier of the recording interaction, which the player runs
 * with a component of its own (`specs/player/rendering` "Recorded spoken
 * answer").
 */
const RECORDING_INTERACTION = "urn:provatia:interaction:recording";

/** Imports the module of the component of the recording interaction. */
function loadRecordingInteraction(): Promise<unknown> {
  return import("../interactions/recording-interaction.js");
}

/**
 * A portable custom interaction, as its component, whose rendering is
 * complete once the interaction's modules have loaded in its frame; the
 * recording interaction as the player's own component, which loads none
 * of the modules the content names.
 */
function portableCustomInteraction(
  element: Element,
  context: RenderContext,
): Node | undefined {
  if (
    element.getAttribute("custom-interaction-type-identifier") ===
    RECORDING_INTERACTION
  ) {
    return interactionRenderer(
      "provatia-recording-interaction",
      loadRecordingInteraction,
    )(element, context);
  }
  const component = interactionRenderer(
    "provatia-portable-custom-interaction",
    loadPortableCustomInteraction,
  )(
    element,
    context,
  ) as HTMLElementTagNameMap["provatia-portable-custom-interaction"];
  context.waitFor(async () => {
    await loadPortableCustomInteraction();
    customElements.upgrade(component);
    await component.construct();
  });
  return component;
}

/**
 * The module of the component of each interaction but the portable custom one,
 * by the interaction's name between `qti-` and `-interaction`. Each import
 * names its module, which the bundler then makes a chunk of its own.
 */
const COMPONENTS: Readonly<Record<string, () => Promise<unknown>>> = {
  associate: () => import("../interactions/associate-interaction.js"),
  choice: () => import("../interactions/choice-interaction.js"),
  drawing: () => import("../interactions/drawing-interaction.js"),
  "end-attempt": () => import("../interactions/end-attempt-interaction.js"),
  "extended-text": () => import("../interactions/extended-text-interaction.js"),
  "gap-match": () => import("../interactions/gap-match-interaction.js"),
  "graphic-associate": () =>
    import("../interactions/graphic-associate-interaction.js"),
  "graphic-gap-match": () =>
    import("../interactions/graphic-gap-match-interaction.js"),
  "graphic-order": () => import("../interactions/graphic-order-interaction.js"),
  hotspot: () => import("../interactions/hotspot-interaction.js"),
  hottext: () => import("../interactions/hottext-interaction.js"),
  "inline-choice": () => import("../interactions/inline-choice-interaction.js"),
  match: () => import("../interactions/match-interaction.js"),
  media: () => import("../interactions/media-interaction.js"),
  order: () => import("../interactions/order-interaction.js"),
  "position-object": () =>
    import("../interactions/position-object-interaction.js"),
  "select-point": () => import("../interactions/select-point-interaction.js"),
  slider: () => import("../interactions/slider-interaction.js"),
  "text-entry": () => import("../interactions/text-entry-interaction.js"),
  upload: () => import("../interactions/upload-interaction.js"),
};

/**
 * The registry the item renderer uses unless it is given another: the
 * built-in renderers, each interaction's component loaded when an item
 * first uses it. The feedback, template content, and rubric blocks that
 * reach it are those the kernel presents, so each is shown.
 */
export const defaultRegistry = new Registry();
defaultRegistry.define("qti-item-body", body);
defaultRegistry.define("qti-stimulus-body", body);
defaultRegistry.define("qti-modal-feedback", feedback);
defaultRegistry.define("qti-test-feedback", feedback);
defaultRegistry.define("qti-prompt", container("div"));
defaultRegistry.define("qti-content-body", contentBody);
defaultRegistry.define("qti-rubric-block", container("div"));
defaultRegistry.define("qti-feedback-block", container("div"));
defaultRegistry.define("qti-feedback-inline", container("span"));
defaultRegistry.define("qti-template-block", container("div"));
defaultRegistry.define("qti-template-inline", container("span"));
defaultRegistry.define("qti-hottext", (element, context) =>
  chosen(element, context.renderChildren(element)),
);
defaultRegistry.define("qti-gap", (element) => chosen(element));
defaultRegistry.define("qti-position-object-stage", positionObjectStage);
defaultRegistry.define(
  "qti-portable-custom-interaction",
  portableCustomInteraction,
);
for (const [name, load] of Object.entries(COMPONENTS)) {
  defaultRegistry.define(
    `qti-${name}-interaction`,
    interactionRenderer(`provatia-${name}-interaction`, load),
  );
}
