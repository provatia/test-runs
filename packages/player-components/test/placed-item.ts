/** The item renderer, placed in the page showing an item. */
import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { onTestFinished } from "vitest";

import { ENGLISH } from "../src/locales/english.ts";
import type { Locale } from "../src/locales/locale.ts";
import { LocalizedElement } from "../src/localized-element.ts";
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
 * Places `element` in the page, its components and theirs in English where
 * the test gives them no locale, and removes it once the test finishes, so
 * that what the next test finds in the page is its own.
 */
export function placeInPage(element: Element): void {
  for (const placed of [element, ...element.querySelectorAll("*")]) {
    // A component shows nothing until its host gives it a locale.
    if (
      placed instanceof LocalizedElement &&
      (placed.locale as Locale | undefined) === undefined
    ) {
      placed.locale = ENGLISH;
    }
  }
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
  const root = item.shadowRoot?.querySelector('[part="body"]')?.shadowRoot;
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
    ({ textContent }) => textContent.trim().replaceAll(/\s+/g, " ") === text,
  );
  return holder && getComputedStyle(holder).direction;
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
