import { copyGlobalAttributes } from "./html-subset.js";
import { interactionRenderer } from "../interactions/renderer.js";
import { Registry, type RenderContext, type Renderer } from "./registry.js";

/**
 * The QTI element `element` of content shown as an element `tagName`
 * holding its rendered content, with the class named as the QTI element
 * and those it declares, and its `id`, language, and ARIA attributes.
 */
function containerOf(
  tagName: "div" | "span",
  element: Element,
  context: RenderContext,
): HTMLElement {
  const rendered = document.createElement(tagName);
  rendered.className =
    `${element.localName} ${element.getAttribute("class") ?? ""}`.trim();
  copyGlobalAttributes(element, rendered);
  rendered.append(context.renderChildren(element));
  return rendered;
}

/** A renderer that shows each element as {@link containerOf} does. */
function container(tagName: "div" | "span"): Renderer {
  return (element, context) => containerOf(tagName, element, context);
}

/**
 * A hottext, as a run of its content carrying the hottext's identifier as
 * `data-choice-identifier`, which the hottext interaction's component
 * makes selectable.
 */
function hottext(element: Element, context: RenderContext): HTMLElement {
  const rendered = containerOf("span", element, context);
  rendered.dataset["choiceIdentifier"] =
    element.getAttribute("identifier") ?? "";
  return rendered;
}

/**
 * A gap, empty, with the class `qti-gap` and those the gap declares, its
 * `id`, language, and ARIA attributes, and carrying the gap's identifier
 * as `data-choice-identifier`, which the gap match interaction's component
 * fills with the choice the candidate places in it.
 */
function gap(element: Element): HTMLElement {
  const rendered = document.createElement("span");
  rendered.className = `qti-gap ${element.getAttribute("class") ?? ""}`.trim();
  copyGlobalAttributes(element, rendered);
  rendered.dataset["choiceIdentifier"] =
    element.getAttribute("identifier") ?? "";
  return rendered;
}

/**
 * A position object stage, as its position object interactions, each of
 * whose components shows the stage's image with the interaction's object
 * over it; the image is not shown apart from them. It carries the class
 * named as the QTI element alone, since the XSD's PositionObjectStageDType
 * declares no `class`.
 */
function positionObjectStage(
  element: Element,
  context: RenderContext,
): HTMLElement {
  const rendered = document.createElement("div");
  rendered.className = element.localName;
  copyGlobalAttributes(element, rendered);
  rendered.append(
    context.renderChildren(
      element,
      [...element.children].filter(
        (child) => child.localName !== "qti-position-object-interaction",
      ),
    ),
  );
  return rendered;
}

/**
 * The content of a `qti-content-body`, which wraps the content of rubric
 * blocks, feedback, and template blocks without a presentation of its own.
 */
function contentBody(element: Element, context: RenderContext): Node {
  return context.renderChildren(element);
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
  context.waitFor(
    loadPortableCustomInteraction().then(() => {
      customElements.upgrade(component);
      return component.constructed;
    }),
  );
  return component;
}

/**
 * The module of the component of each interaction but the portable custom
 * and the extended text one, by the interaction's name between `qti-` and `-interaction`. Each
 * import names its module, which the bundler then makes a chunk of its own.
 */
const COMPONENTS: Readonly<Record<string, () => Promise<unknown>>> = {
  associate: () => import("../interactions/associate-interaction.js"),
  choice: () => import("../interactions/choice-interaction.js"),
  drawing: () => import("../interactions/drawing-interaction.js"),
  "end-attempt": () => import("../interactions/end-attempt-interaction.js"),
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
 * An extended text interaction, whose rendering waits for the code of the
 * controls that `data-clipboard="interaction"` asks for too: its field takes
 * no typing without them, so that a failure to load them is to be told.
 */
function extendedTextInteraction(
  element: Element,
  context: RenderContext,
): Node | undefined {
  if (element.getAttribute("data-clipboard") === "interaction") {
    context.waitFor(import("../interactions/written-answer-editing.js"));
  }
  return interactionRenderer(
    "provatia-extended-text-interaction",
    () => import("../interactions/extended-text-interaction.js"),
  )(element, context);
}

/**
 * The registry the item renderer uses unless it is given another: the
 * built-in renderers, each interaction's component loaded when an item
 * first uses it. The feedback, template content, and rubric blocks that
 * reach it are those the kernel presents, so each is shown.
 *
 * @example
 * ```ts
 * import { defaultRegistry } from "@provatia/player-components";
 *
 * // Whether the player has a component of its own for order interactions.
 * console.log(defaultRegistry.get("qti-order-interaction") !== undefined);
 * ```
 */
export const defaultRegistry = new Registry();
defaultRegistry.define("qti-prompt", container("div"));
defaultRegistry.define("qti-content-body", contentBody);
defaultRegistry.define("qti-rubric-block", container("div"));
defaultRegistry.define("qti-feedback-block", container("div"));
defaultRegistry.define("qti-feedback-inline", container("span"));
defaultRegistry.define("qti-template-block", container("div"));
defaultRegistry.define("qti-template-inline", container("span"));
defaultRegistry.define("qti-hottext", hottext);
defaultRegistry.define("qti-gap", gap);
defaultRegistry.define("qti-position-object-stage", positionObjectStage);
defaultRegistry.define(
  "qti-portable-custom-interaction",
  portableCustomInteraction,
);
defaultRegistry.define(
  "qti-extended-text-interaction",
  extendedTextInteraction,
);
for (const [name, load] of Object.entries(COMPONENTS)) {
  defaultRegistry.define(
    `qti-${name}-interaction`,
    interactionRenderer(`provatia-${name}-interaction`, load),
  );
}
