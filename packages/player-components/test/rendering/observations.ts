/**
 * Checking what the player shows against the observations of a rendering
 * fixture.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import {
  allThroughShadowRoots,
  findThroughShadowRoots,
} from "@provatia/browser-testing/shadow-roots";
import {
  choicePart,
  interactionPart,
  OVERLAY_PART,
  PAIR_PARTS,
  PLAY_PART,
  REWIND_PART,
} from "@provatia/player-testing/parts";
import { expect } from "vitest";
import { page } from "vitest/browser";

import type { Observation } from "./fixtures.ts";

/** The values of `display` that lay a box out as a block, on lines of its own. */
const BLOCK_DISPLAYS = new Set([
  "block",
  "flex",
  "flow-root",
  "grid",
  "list-item",
  "table",
]);

/**
 * The WAI-ARIA relations of a list of ID references, each with the property
 * that reflects the elements it names: those the attribute names in the
 * element's tree, or those given to an element of a shadow root from the
 * tree around it.
 */
const RELATIONS = {
  "aria-controls": "ariaControlsElements",
  "aria-describedby": "ariaDescribedByElements",
  "aria-details": "ariaDetailsElements",
  "aria-errormessage": "ariaErrorMessageElements",
  "aria-flowto": "ariaFlowToElements",
  "aria-labelledby": "ariaLabelledByElements",
  "aria-owns": "ariaOwnsElements",
} as const;

/**
 * The ids of the elements `element` relates to by `name`, a WAI-ARIA
 * relation the browser reflects, space-separated, or `undefined` for
 * another attribute.
 */
function relatedIds(element: Element, name: string): string | undefined {
  if (name === "aria-activedescendant") {
    return element.ariaActiveDescendantElement?.id ?? "";
  }
  if (!Object.hasOwn(RELATIONS, name)) {
    return undefined;
  }
  const property = RELATIONS[name as keyof typeof RELATIONS];
  return property in element
    ? (element[property] ?? []).map((related) => related.id).join(" ")
    : undefined;
}

/** The HTML attributes whose value is a URL. */
const URL_ATTRIBUTES = new Set([
  "cite",
  "data",
  "href",
  "longdesc",
  "poster",
  "src",
]);

/**
 * Whether `element` shows its text in a font whose characters keep one
 * width, as a narrow and a wide letter measure.
 */
function isMonospace(element: Element): boolean {
  const context = document.createElement("canvas").getContext("2d");
  if (context === null) {
    throw new Error("the browser draws no two-dimensional canvas");
  }
  context.font = getComputedStyle(element).font;
  return (
    context.measureText("iiiiiiii").width ===
    context.measureText("MMMMMMMM").width
  );
}

/**
 * Whether `field`, a text field, is sized to show `lines` lines: its
 * content box is from three quarters to one and a half times as high.
 */
function isSizedForLines(field: Element, lines: number): boolean {
  const style = getComputedStyle(field);
  const content = [
    style.borderTopWidth,
    style.paddingTop,
    style.paddingBottom,
    style.borderBottomWidth,
  ].reduce(
    (height, edge) => height - Number.parseFloat(edge),
    field.getBoundingClientRect().height,
  );
  const expected = Number.parseFloat(style.lineHeight) * lines;
  return content >= expected * 0.75 && content <= expected * 1.5;
}

/**
 * Whether `field`, a text field, is sized to show `characters` characters:
 * its content box is from three quarters to one and a half times as wide
 * as that many zeros of its font. A browser sizes a field by the average
 * width of its font's characters, which differs from font to font, so the
 * width of a zero, the `ch` unit of CSS, measures it only roughly.
 */
function isSizedFor(field: Element, characters: number): boolean {
  const style = getComputedStyle(field);
  const context = document.createElement("canvas").getContext("2d");
  if (context === null) {
    throw new Error("the browser draws no two-dimensional canvas");
  }
  context.font = style.font;
  const zeros = context.measureText("0").width * characters;
  const content = [
    style.borderLeftWidth,
    style.paddingLeft,
    style.paddingRight,
    style.borderRightWidth,
  ].reduce(
    (width, edge) => width - Number.parseFloat(edge),
    field.getBoundingClientRect().width,
  );
  return content >= zeros * 0.75 && content <= zeros * 1.5;
}

/** What `element` holds: the option its list has selected, or its value. */
function valueOf(element: Element): string | undefined {
  if (element instanceof HTMLSelectElement) {
    return element.selectedOptions[0]?.text;
  }
  return element instanceof HTMLInputElement ||
    element instanceof HTMLTextAreaElement
    ? element.value
    : undefined;
}

/**
 * The parent of `node` in the flat tree, in which the page is laid out and
 * read: the slot a node is assigned to, and a shadow root's host.
 */
function flatParent(node: Node): Node | null {
  if ((node instanceof Element || node instanceof Text) && node.assignedSlot) {
    return node.assignedSlot;
  }
  return node instanceof ShadowRoot ? node.host : node.parentNode;
}

/** The children of `node` in the flat tree. */
function flatChildren(node: Node): Node[] {
  if (node instanceof HTMLSlotElement && node.assignedNodes().length > 0) {
    return node.assignedNodes();
  }
  return [
    ...(node instanceof Element && node.shadowRoot !== null
      ? [node.shadowRoot]
      : []),
    ...node.childNodes,
  ];
}

/** `node` and its ancestors in the flat tree, from `node` up. */
function flatAncestors(node: Node): Node[] {
  const ancestors: Node[] = [];
  for (let at: Node | null = node; at !== null; at = flatParent(at)) {
    ancestors.push(at);
  }
  return ancestors;
}

/** Whether `container` holds `node` as the page lays it out. */
function holds(container: Node, node: Node): boolean {
  return flatAncestors(node).includes(container);
}

/** Whether `first` comes before `second` in the reading order. */
function precedes(first: Node, second: Node): boolean {
  const firstPath = flatAncestors(first).reverse();
  const secondPath = flatAncestors(second).reverse();
  let depth = 0;
  while (firstPath[depth] === secondPath[depth]) {
    depth += 1;
  }
  const parent = firstPath[depth - 1];
  const firstChild = firstPath[depth];
  const secondChild = secondPath[depth];
  if (
    parent === undefined ||
    firstChild === undefined ||
    secondChild === undefined
  ) {
    return false;
  }
  const children = flatChildren(parent);
  return children.indexOf(firstChild) < children.indexOf(secondChild);
}

/**
 * The language of `element`'s text: the `lang` of the nearest element of
 * its tree that has one, or of its tree's host, as HTML determines it.
 */
function languageOf(element: Element): string | undefined {
  for (
    let at: Node | null = element;
    at !== null;
    at = at instanceof ShadowRoot ? at.host : at.parentNode
  ) {
    if (at instanceof Element && at.hasAttribute("lang")) {
      return at.getAttribute("lang") ?? undefined;
    }
  }
  return undefined;
}

/**
 * The innermost of `elements`: each that holds none of the others, as an
 * element showing a text holds the elements around it that show the same.
 */
function innermost(elements: readonly Element[]): Element[] {
  return elements.filter(
    (element) =>
      !elements.some((other) => other !== element && holds(element, other)),
  );
}

/**
 * Whether `element` is visible to the candidate: rendered, or an option of
 * a list that is, which the browser shows once the list opens.
 */
function isShown(element: Element): boolean {
  return element instanceof HTMLOptionElement
    ? (element.closest("select")?.checkVisibility() ?? false)
    : element.checkVisibility();
}

/** The elements in `interaction`, its shadow roots included, of `selector`. */
function partsOf(interaction: Element, selector: string): Element[] {
  return [
    ...allThroughShadowRoots(interaction.shadowRoot ?? interaction, selector),
    ...(interaction.shadowRoot === null
      ? []
      : allThroughShadowRoots(interaction, selector)),
  ];
}

/**
 * The controls of the choice `choice` of `interaction`. A match interaction
 * shows a choice of its first set as a group of controls, one for each
 * choice of its second, and marks each control with the pair it makes.
 */
function choiceControls(interaction: Element, choice: string): Element[] {
  const own = partsOf(interaction, choicePart(choice));
  if (own.length > 0) {
    return own;
  }
  return partsOf(interaction, PAIR_PARTS).flatMap((control) => {
    const [source, target] = (control.getAttribute("data-pair") ?? "").split(
      " ",
    );
    const group = control.closest('[role="group"], [role="radiogroup"]');
    return target === choice
      ? [control]
      : source === choice && group !== null
        ? [group]
        : [];
  });
}

/** The controls of the player that `observation` finds by `control`. */
function controls({ control, within }: Observation): Element[] {
  const interaction =
    within === undefined
      ? undefined
      : findThroughShadowRoots(
          document.body,
          interactionPart(within.interaction),
        );
  if (interaction === undefined) {
    return [];
  }
  switch (control) {
    case "play":
      return partsOf(interaction, PLAY_PART);
    case "rewind":
      return partsOf(interaction, REWIND_PART);
    default:
      return choiceControls(interaction, within?.choice ?? "");
  }
}

/** Whether the accessible name of `element` is `name`. */
function isNamed(element: Element, name: string): boolean {
  try {
    expect(element).toHaveAccessibleName(name);
    return true;
  } catch {
    return false;
  }
}

/** The elements, visible in the page, that the locators of `observation` find. */
function found(observation: Observation): Element[] {
  if (observation.control !== undefined) {
    const { name } = observation;
    return controls(observation).filter(
      (element) =>
        isShown(element) && (name === undefined || isNamed(element, name)),
    );
  }
  if (observation.media !== undefined) {
    return allThroughShadowRoots(document, observation.media);
  }
  if (observation.id !== undefined) {
    return allThroughShadowRoots(document, `[id="${observation.id}"]`).filter(
      isShown,
    );
  }
  let locator =
    observation.role === undefined
      ? page.getByText(observation.text ?? "", { exact: true })
      : page.getByRole(observation.role, {
          ...(observation.name === undefined
            ? {}
            : { name: observation.name, exact: true }),
          ...(observation.level === undefined
            ? {}
            : { level: observation.level }),
        });
  if (observation.role !== undefined && observation.text !== undefined) {
    locator = locator.filter({ hasText: observation.text });
  }
  return innermost(locator.elements().filter(isShown));
}

/** The one element the player shows for the text `text`. */
function shownText(text: string): Element {
  const [element] = found({ text });
  if (element === undefined) {
    throw new Error(`the player shows no "${text}"`);
  }
  return element;
}

/**
 * The value `element` must carry for the attribute `name`, given as
 * `expected` in a fixture whose files are served under `base`: a URL
 * resolved against `base`, and every other value as written.
 */
function carried(name: string, expected: string, base: URL): string {
  if (URL_ATTRIBUTES.has(name)) {
    return new URL(expected, base).href;
  }
  if (name === "srcset") {
    return expected
      .split(",")
      .map((candidate) => {
        const [url = "", ...descriptors] = candidate.trim().split(/\s+/);
        return [new URL(url, base).href, ...descriptors].join(" ");
      })
      .join(", ");
  }
  return expected;
}

/**
 * What of `attributes`, the attributes an observation expects by name, or
 * `null` for one that must be absent, `element` breaks: a value it carries
 * otherwise, a WAI-ARIA relation to other elements than those whose ids
 * are expected, or an ID reference, of a header cell or of a relation the
 * browser does not reflect, that names no element of its tree.
 */
function attributeDepartures(
  element: Element,
  attributes: Observation["attributes"] = {},
  base: URL,
): string[] {
  const tree = element.getRootNode() as Document | ShadowRoot;
  return Object.entries(attributes).flatMap(([name, expected]) => {
    const related = relatedIds(element, name);
    if (related !== undefined) {
      return related === (expected ?? "")
        ? []
        : [`its ${name} names ${related || "no element"}`];
    }
    const value = element.getAttribute(name);
    if (expected === null) {
      return value === null ? [] : [`it carries ${name}="${value}"`];
    }
    if (value !== carried(name, expected, base)) {
      return [`its ${name} is ${value ?? "absent"}`];
    }
    if (name !== "headers" && !Object.hasOwn(RELATIONS, name)) {
      return [];
    }
    return value
      .split(/\s+/)
      .filter((reference) => tree.getElementById(reference) === null)
      .map(
        (reference) => `its ${name} names ${reference}, absent from its tree`,
      );
  });
}

/**
 * The accessible description of `element`: the text of the elements its
 * `aria-describedby` relates it to, in order, each run of whitespace read
 * as one space, else its `aria-description`, as Accessible Name and
 * Description Computation 1.2 takes them; the description of an image
 * from content, its `title`, is never given here.
 */
function descriptionOf(element: Element): string {
  const related = element.ariaDescribedByElements ?? [];
  const text =
    related.length > 0
      ? related.map((describing) => describing.textContent).join(" ")
      : (element.getAttribute("aria-description") ?? "");
  return text.replaceAll(/\s+/g, " ").trim();
}

/**
 * The size `element` is shown at: the size of the font of its text, times
 * the zoom of the element and of every element around it in the flat
 * tree, or, when it shows no text, as an image, the width of its box. A
 * font's size measures its text where the width of the text would not: a
 * system font may draw text of another size with letters of other shapes.
 */
function shownSize(element: Element): number {
  if (element.textContent.trim() === "") {
    return element.getBoundingClientRect().width;
  }
  const zoom = flatAncestors(element)
    .filter((at) => at instanceof Element)
    .reduce((product, at) => product * Number(getComputedStyle(at).zoom), 1);
  return Number.parseFloat(getComputedStyle(element).fontSize) * zoom;
}

/**
 * The colour `element` is shown on: its own background colour, or that of
 * the nearest element around it in the flat tree that has one; the page's
 * canvas is white where none has.
 */
function backgroundOf(element: Element): string {
  for (const at of flatAncestors(element)) {
    if (at instanceof Element) {
      const background = getComputedStyle(at).backgroundColor;
      if (background !== "rgba(0, 0, 0, 0)") {
        return background;
      }
    }
  }
  return "rgb(255, 255, 255)";
}

/** What a PNP document changes of how an element is shown. */
export interface Appearance {
  readonly size: number;
  /** The space from one of its lines to the next, in its font size. */
  readonly lineHeight: number;
  /** The colour of its text, and the one it is shown on. */
  readonly color: string;
  readonly background: string;
}

function appearanceOf(element: Element): Appearance {
  const { fontSize, lineHeight, color } = getComputedStyle(element);
  return {
    size: shownSize(element),
    lineHeight: Number.parseFloat(lineHeight) / Number.parseFloat(fontSize),
    color,
    background: backgroundOf(element),
  };
}

/** Whether `observation` states what a PNP document changes. */
export function isRelative({
  magnified,
  recolored,
  lineHeight,
}: Observation): boolean {
  return (
    magnified !== undefined ||
    recolored !== undefined ||
    lineHeight !== undefined
  );
}

/**
 * The relative luminance, as WCAG 2.2 defines it, of `color`, a colour as
 * CSS Object Model serialises one in the sRGB space.
 */
function luminance(color: string): number {
  const [red = 0, green = 0, blue = 0] = (color.match(/[\d.]+/g) ?? []).map(
    (channel) => {
      const value = Number(channel) / 255;
      return value <= 0.04045
        ? value / 12.92
        : ((value + 0.055) / 1.055) ** 2.4;
    },
  );
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/**
 * The highlights of the line reader the player shows that lie across the
 * line `element` is laid out on: elements of the part `line-reader` whose
 * box spans the middle of the element's first line.
 */
function highlightsOver(element: Element): Element[] {
  const range = document.createRange();
  range.selectNodeContents(element);
  const [line] = range.getClientRects();
  if (line === undefined) {
    return [];
  }
  const middle = line.top + line.height / 2;
  return allThroughShadowRoots(document, '[part~="line-reader"]').filter(
    (highlight) => {
      const box = highlight.getBoundingClientRect();
      return (
        highlight.checkVisibility() && box.top <= middle && box.bottom >= middle
      );
    },
  );
}

/**
 * The width, in CSS pixels, of each element around `element` in the flat
 * tree that holds `other` too.
 */
function sharedWidths(element: Element, other: Element): number[] {
  return flatAncestors(element)
    .filter((at) => at instanceof Element)
    .filter((at) => holds(at, other))
    .map((at) => Math.round(at.getBoundingClientRect().width));
}

/**
 * Where the top left corner of `element` lies on the image of the graphic
 * interaction that draws it, in the coordinates of the image, which the
 * `viewBox` of the overlay above the image states.
 */
function cornerOnImage(element: Element): [number, number] | undefined {
  const overlay = element.closest(OVERLAY_PART);
  if (overlay === null) {
    return undefined;
  }
  const [, , width = 0, height = 0] = (overlay.getAttribute("viewBox") ?? "")
    .split(" ")
    .map(Number);
  const image = overlay.getBoundingClientRect();
  const own = element.getBoundingClientRect();
  return [
    Math.round(((own.left - image.left) * width) / image.width),
    Math.round(((own.top - image.top) * height) / image.height),
  ];
}

/** The text tracks that `media` shows, whether or not their files have loaded. */
function shownTracks(media: HTMLMediaElement): HTMLTrackElement[] {
  return [...media.querySelectorAll("track")].filter(
    ({ track }) => track.mode === "showing",
  );
}

/** What of `observation` `element` breaks, if anything. */
function departures(
  element: Element,
  observation: Observation,
  item: Element,
  base: URL,
  defaults: ReadonlyMap<Observation, Appearance>,
): string[] {
  const broken: string[] = [];
  const style = getComputedStyle(element);
  // A control is found in the interaction and the choice it is of.
  if (observation.within !== undefined && observation.control === undefined) {
    const interaction = findThroughShadowRoots(
      item.shadowRoot ?? item,
      `[data-response-identifier="${observation.within.interaction}"]`,
    );
    const found =
      interaction === undefined || observation.within.choice === undefined
        ? interaction
        : findThroughShadowRoots(
            interaction,
            `[data-choice-identifier="${observation.within.choice}"]`,
          );
    // A choice that is a control shows its content in its label.
    const container = found?.closest("label") ?? found;
    if (container === undefined || !holds(container, element)) {
      broken.push(
        `it is not shown within ${JSON.stringify(observation.within)}`,
      );
    }
  }
  if (
    observation.language !== undefined &&
    languageOf(element) !== observation.language
  ) {
    broken.push(`its language is ${languageOf(element) ?? "not stated"}`);
  }
  if (
    observation.direction !== undefined &&
    style.direction !== observation.direction
  ) {
    broken.push(`its direction is ${style.direction}`);
  }
  for (const [property, value] of Object.entries(observation.style ?? {})) {
    const computed = style.getPropertyValue(property);
    if (computed !== value) {
      broken.push(`its ${property} is ${computed}`);
    }
  }
  broken.push(...attributeDepartures(element, observation.attributes, base));
  if (observation.above !== undefined) {
    const own = element.getBoundingClientRect();
    const below = shownText(observation.above).getBoundingClientRect();
    if (
      own.bottom > below.top ||
      own.right <= below.left ||
      below.right <= own.left
    ) {
      broken.push(`it is not laid out above "${observation.above}"`);
    }
  }
  if (observation.beside !== undefined) {
    const own = element.getBoundingClientRect();
    const other = shownText(observation.beside).getBoundingClientRect();
    if (own.bottom <= other.top || other.bottom <= own.top) {
      broken.push(`it is not laid out beside "${observation.beside}"`);
    }
  }
  if (observation.container !== undefined) {
    const { with: other, width } = observation.container;
    const widths = sharedWidths(element, shownText(other));
    if (!widths.includes(width)) {
      broken.push(
        `the elements that hold it and "${other}" are ${widths.join(", ")} pixels wide`,
      );
    }
  }
  if (observation.at !== undefined) {
    const corner = cornerOnImage(element);
    if (corner?.join(" ") !== observation.at.join(" ")) {
      broken.push(`it is drawn at ${corner?.join(" ") ?? "no image"}`);
    }
  }
  if (
    observation.description !== undefined &&
    descriptionOf(element) !== observation.description
  ) {
    broken.push(`its description is "${descriptionOf(element)}"`);
  }
  const byDefault = defaults.get(observation);
  if (byDefault !== undefined) {
    const { size, lineHeight, color, background } = appearanceOf(element);
    const magnified = size / byDefault.size;
    if (
      observation.magnified !== undefined &&
      Math.abs(magnified - observation.magnified) > 0.05 * observation.magnified
    ) {
      broken.push(`it is shown ${magnified.toFixed(2)} times as large`);
    }
    const spaced = lineHeight / byDefault.lineHeight;
    if (
      observation.lineHeight !== undefined &&
      Math.abs(spaced - observation.lineHeight) > 0.01
    ) {
      broken.push(`its lines are ${spaced.toFixed(2)} times as far apart`);
    }
    if (
      observation.recolored === true &&
      (color === byDefault.color || background === byDefault.background)
    ) {
      broken.push(
        `its text is ${color} on ${background}, and was ${byDefault.color} on ${byDefault.background}`,
      );
    }
  }
  if (
    observation.background !== undefined &&
    backgroundOf(element) !== observation.background
  ) {
    broken.push(`it is shown on ${backgroundOf(element)}`);
  }
  if (
    observation.lightOnDark === true &&
    luminance(style.color) <= luminance(backgroundOf(element))
  ) {
    broken.push(
      `its text, ${style.color}, is not lighter than ${backgroundOf(element)}`,
    );
  }
  if (observation.fontSizeOf !== undefined) {
    const other = getComputedStyle(shownText(observation.fontSizeOf)).fontSize;
    if (style.fontSize !== other) {
      broken.push(`its font size is ${style.fontSize}, not ${other}`);
    }
  }
  if (observation.highlight !== undefined) {
    const colors = highlightsOver(element).map((highlight) =>
      highlight instanceof SVGElement
        ? getComputedStyle(highlight).fill
        : getComputedStyle(highlight).backgroundColor,
    );
    if (!colors.includes(observation.highlight)) {
      broken.push(
        `its line is highlighted in ${colors.join(", ") || "no colour"}`,
      );
    }
  }
  if (observation.monospace === true && !isMonospace(element)) {
    broken.push("its font gives its characters widths of their own");
  }
  if (
    observation.after !== undefined &&
    !precedes(shownText(observation.after), element)
  ) {
    broken.push(`it does not follow "${observation.after}"`);
  }
  if (
    observation.characters !== undefined &&
    !isSizedFor(element, observation.characters)
  ) {
    broken.push(
      `it is not sized for ${String(observation.characters)} characters`,
    );
  }
  if (
    observation.lines !== undefined &&
    !isSizedForLines(element, observation.lines)
  ) {
    broken.push(`it is not sized for ${String(observation.lines)} lines`);
  }
  if (
    observation.value !== undefined &&
    valueOf(element) !== observation.value
  ) {
    broken.push(`it holds "${valueOf(element) ?? ""}"`);
  }
  if (observation.block === true && !BLOCK_DISPLAYS.has(style.display)) {
    broken.push(`it is laid out as ${style.display}`);
  }
  if (
    observation.modal === true &&
    !flatAncestors(element).some(
      (at) => at instanceof Element && at.matches(":modal"),
    )
  ) {
    broken.push("it is not in a modal dialog");
  }
  if (observation.source !== undefined) {
    const source =
      element instanceof HTMLImageElement || element instanceof HTMLMediaElement
        ? element.currentSrc
        : "";
    if (source !== new URL(observation.source, base).href) {
      broken.push(`it shows ${source || "no file"}`);
    }
  }
  if (element instanceof HTMLMediaElement) {
    const shownCaptions = shownTracks(element)
      .filter(
        ({ kind, readyState }) =>
          kind === "captions" && readyState === HTMLTrackElement.LOADED,
      )
      .map(({ track }) => track.language);
    if (
      observation.showing !== undefined &&
      !shownCaptions.includes(observation.showing)
    ) {
      broken.push(
        `it shows captions in ${shownCaptions.join(", ") || "no language"}`,
      );
    }
    if (observation.playing === true && element.paused) {
      broken.push("it is not playing");
    }
    if (observation.controls === true && !element.controls) {
      broken.push("it offers no controls");
    }
    const captions = [...element.textTracks]
      .filter((track) => track.kind === "captions")
      .map((track) => track.language);
    if (
      observation.captions !== undefined &&
      !observation.captions.every((language) => captions.includes(language))
    ) {
      broken.push(
        `it offers captions in ${captions.join(", ") || "no language"}`,
      );
    }
  }
  return broken;
}

/** Resolves once the file of `track`, which is shown, has loaded or failed to. */
async function trackSettled(track: HTMLTrackElement): Promise<void> {
  if (track.readyState < HTMLTrackElement.LOADED) {
    await Promise.race([nextEvent(track, "load"), nextEvent(track, "error")]);
  }
}

/**
 * Resolves once `media` has chosen the resource it plays, if it names one:
 * a media element fires `loadstart` once it has set its current source.
 */
async function resourceChosen(media: HTMLMediaElement): Promise<void> {
  const namesResource =
    media.hasAttribute("src") || media.querySelector("source") !== null;
  if (namesResource && media.currentSrc === "") {
    await nextEvent(media, "loadstart");
  }
}

/**
 * Resolves once every image the page shows and every caption track of its
 * media has loaded or failed to, and every audio and video has chosen the
 * resource it plays, so that what each shows and the size it takes are
 * settled.
 */
export async function mediaSettled(): Promise<void> {
  const elements = allThroughShadowRoots(document, "img, audio, video");
  await Promise.all(
    elements.map(async (element) => {
      if (element instanceof HTMLImageElement) {
        await element.decode().catch(() => undefined);
      } else if (element instanceof HTMLMediaElement) {
        await resourceChosen(element);
        await Promise.all(shownTracks(element).map(trackSettled));
      }
    }),
  );
}

/**
 * The appearance of the element each relative observation of `observations`
 * finds, which the player shows without the PNP document when this is
 * measured.
 */
export function defaultAppearances(
  observations: readonly Observation[],
): Map<Observation, Appearance> {
  return new Map(
    observations.filter(isRelative).map((observation) => {
      const [element] = found(observation);
      if (element === undefined) {
        throw new Error(
          `without the PNP document, nothing the player shows is found for ${JSON.stringify(observation)}`,
        );
      }
      return [observation, appearanceOf(element)];
    }),
  );
}

/**
 * Expects the player in `item`, and the page around it, to show what
 * `observation` describes: an element its locators find of which every
 * statement holds, a relative one measured against `defaults`. The
 * fixture's files are served under `base`.
 */
export function expectShown(
  item: Element,
  observation: Observation,
  base: string,
  defaults: ReadonlyMap<Observation, Appearance>,
): void {
  const candidates = found(observation);
  const reasons = candidates.map((element) =>
    departures(element, observation, item, new URL(base), defaults),
  );
  expect(
    reasons.some((broken) => broken.length === 0)
      ? []
      : candidates.length === 0
        ? ["nothing the player shows is found"]
        : reasons.flat(),
    JSON.stringify(observation),
  ).toEqual([]);
}

/**
 * Expects the player in `item`, and the page around it, to show nothing
 * that `observation` describes: no element its locators find of which
 * every statement holds. The fixture's files are served under `base`.
 * A relative observation says nothing of what is hidden, and is refused.
 */
export function expectHidden(
  item: Element,
  observation: Observation,
  base: string,
): void {
  if (isRelative(observation)) {
    throw new Error(
      `a hidden observation is relative: ${JSON.stringify(observation)}`,
    );
  }
  const shown = found(observation).filter(
    (element) =>
      departures(element, observation, item, new URL(base), new Map())
        .length === 0,
  );
  expect(shown, `not ${JSON.stringify(observation)}`).toEqual([]);
}
