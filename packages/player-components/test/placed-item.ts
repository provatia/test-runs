/** The item renderer, placed in the page showing an item. */
import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { onTestFinished } from "vitest";

import { bodyOf, inEnglish } from "../gallery/support.ts";
import {
  type ActiveSupports,
  defaultRegistry,
  NO_SUPPORTS,
  type ProvatiaItem,
  type Registry,
  ResponseChangedEvent,
} from "../src/index.ts";

/** The base URL the items' asset URLs resolve against. */
const BASE = "https://kernel.example";

/** What an item renderer is given besides its markup. */
export interface Placement {
  /** The URL its asset URLs resolve against, unless {@link BASE}. */
  readonly base?: string;
  readonly responses?: Readonly<Record<ResponseId, QtiValue>>;
  readonly readOnly?: boolean;
  readonly supports?: ActiveSupports;
}

/**
 * Places `element` in the page, {@link inEnglish}, and removes it once the test
 * finishes, so that what the next test finds in the page is its own.
 */
export function placeInPage(element: Element): void {
  inEnglish(element);
  document.body.append(element);
  onTestFinished(() => element.remove());
}

/**
 * Places an item renderer showing `markup` with `registry` in the page, as
 * {@link placeInPage} does.
 */
export function placeItem(
  markup: string,
  registry: Registry = defaultRegistry,
): ProvatiaItem {
  const item = document.createElement("provatia-item");
  item.base = BASE;
  item.registry = registry;
  item.markup = markup;
  placeInPage(item);
  return item;
}

/**
 * The shadow root of the body `item` shows, which holds the body's content
 * with the item's stylesheets.
 */
export function bodyRoot(item: HTMLElement): ShadowRoot {
  const root = bodyOf(item);
  if (!root) {
    throw new Error("the item renderer shows no body");
  }
  return root;
}

/**
 * The element of the shadow root of `component` that `selector` finds;
 * throws where it finds none, naming what is missing as `what`.
 */
export function partOf(
  component: Element,
  selector: string,
  what: string,
): HTMLElement {
  const found = component.shadowRoot?.querySelector<HTMLElement>(selector);
  if (!found) {
    throw new Error(`the component shows no ${what}`);
  }
  return found;
}

/**
 * The direction in which `component` lays out `text`, a whole text of the
 * interface; undefined where it does not show it.
 */
export function directionOf(
  component: HTMLElement,
  text: string,
): string | undefined {
  const holder = allThroughShadowRoots(
    component.shadowRoot ?? component,
    "*",
  ).findLast(
    ({ textContent }) =>
      textContent
        // The marks of direction that the lists of WebKit on a Mac hold.
        .replaceAll(/[\u2066-\u2069]/g, "")
        .trim()
        .replaceAll(/\s+/g, " ") === text,
  );
  return holder && getComputedStyle(holder).direction;
}

/** On how many lines `component` shows `text`, a whole text of the interface. */
export function linesOf(component: HTMLElement, text: string): number {
  const range = document.createRange();
  allThroughShadowRoots(component.shadowRoot ?? component, "*")
    .flatMap(({ childNodes }) => [...childNodes])
    .filter((node) => node instanceof Text && node.data.trim() === text)
    .forEach((node) => range.selectNodeContents(node));
  return range.getClientRects().length;
}

/**
 * The handle of `choice`, a choice a candidate drags, from which alone a
 * touch drags it; throws where the choice shows none.
 */
export function handleOf(choice: Element): Element {
  const handle = choice.querySelector(".handle");
  if (handle === null) {
    throw new Error("the choice shows no handle");
  }
  return handle;
}

/**
 * An item renderer placed in the page showing `markup`, with `responses`,
 * read-only where `readOnly`, and with `supports` turned on, once
 * rendered, the component `tagName` of its interaction, and the responses
 * its interactions report, by response identifier, as they are reported.
 */
export async function placeInteraction<Tag extends keyof HTMLElementTagNameMap>(
  markup: string,
  tagName: Tag,
  {
    base = BASE,
    responses = {},
    readOnly = false,
    supports = NO_SUPPORTS,
  }: Placement = {},
): Promise<{
  item: ProvatiaItem;
  component: HTMLElementTagNameMap[Tag];
  reported: Map<string, QtiValue>;
}> {
  const item = placeItem(markup);
  item.base = base;
  item.responses = responses;
  item.readOnly = readOnly;
  item.supports = supports;
  const reported = new Map<string, QtiValue>();
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    if (event.value !== undefined) {
      reported.set(event.identifier, event.value);
    }
  });
  await item.updateComplete;
  const component = bodyRoot(item).querySelector(tagName);
  if (component === null) {
    throw new Error(`the item renderer shows no ${tagName}`);
  }
  return { item, component, reported };
}

/**
 * The HTML of what `body` shows, without the comments Lit marks it with and
 * the whitespace its template places around it.
 */
export function shown(body: Element): string {
  return body.innerHTML.replaceAll(/<!--.*?-->/g, "").trim();
}

/**
 * An item renderer placed in the page showing `markup` with `registry`, and
 * the element of its body that holds the body's content, once rendered.
 */
export async function renderBody(markup: string, registry?: Registry) {
  const item = placeItem(markup, registry);
  await item.updateComplete;
  const body = bodyRoot(item).querySelector(".qti-item-body");
  if (!body) {
    throw new Error("the item renderer shows no body");
  }
  return { item, body };
}
