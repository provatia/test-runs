/** What more than one entry of the gallery uses. */
import type { QtiValue, ResponseConstraint } from "@provatia/kernel-client";

import { itemMarkup } from "../samples/items.ts";
import { ENGLISH } from "../src/locales/english.ts";
import type { Locale } from "../src/locales/locale.ts";
import { LocalizedElement } from "../src/localized-element.ts";

/**
 * The path under which the gallery serves its modules of portable custom
 * interactions, `modules/`, as the kernel serves a module and what it loads:
 * `/v1/assets/<grant>/<asset>/`, the grant naming a tenant, a delivery, an
 * hour, and a signature.
 */
export const GALLERY_ASSETS =
  "/v1/assets/ten_01m92pkxq2ebc9va3d6mefk9v4.dlv_01m92q79rwft48nwwxbdjt2j29.493910.4f9d1c0b7a6e3d2f8b5c4a1e0d9f8c7b6a5e4d3c2b1a0f9e8d7c6b5a4f3e2d1c/ast_7wjy0e1sq28vz9m4t6b3c5d8fh/";

/**
 * Why an interaction whose response no constraint governs has no story of
 * an invalid response.
 */
export const NO_CONSTRAINT =
  "The interaction declares no constraint whose message a refusal of the kernel could show, so its response is never invalid.";

/**
 * Gives `shown`, and each component within it, the English locale where it has
 * none, as a host gives the components it places, which show nothing before.
 */
export function inEnglish(shown: Element): void {
  for (const element of [shown, ...shown.querySelectorAll("*")]) {
    if (
      element instanceof LocalizedElement &&
      (element.locale as Locale | undefined) === undefined
    ) {
      element.locale = ENGLISH;
    }
  }
}

/**
 * The shadow root of the body the item renderer `item` shows, which holds
 * the body's content with the item's stylesheets, once rendered.
 */
export function bodyOf(item: HTMLElement): ShadowRoot | null | undefined {
  return item.shadowRoot?.querySelector('[part="body"]')?.shadowRoot;
}

/**
 * Does `act` once the update of `component` completes, as the candidate
 * acts on what it shows. The update of a component whose modules the
 * gallery holds completes, so the promise always settles.
 */
export function onceUpdated(
  component: { readonly updateComplete: Promise<boolean> },
  act: () => void,
): void {
  void component.updateComplete.then(act);
}

/**
 * Focuses the element `find` returns from `component` once the
 * component's update completes, as after the candidate moves the focus to
 * it with the keyboard. A story that finds none fails, as it would show the
 * component without the focus.
 */
export function focusOnceUpdated<
  Component extends { readonly updateComplete: Promise<boolean> },
>(
  component: Component,
  find: (component: Component) => HTMLElement | null | undefined,
): void {
  onceUpdated(component, () => {
    const control = find(component);
    if (control == null) {
      throw new Error("the story finds no control to focus");
    }
    control.focus();
  });
}

/** What the stories of an interaction have in common. */
export interface InteractionArguments {
  /** The responses recorded. */
  readonly responses?: Readonly<Record<string, QtiValue>>;
  /**
   * The constraints the kernel named of each response when it refused the
   * item's submission.
   */
  readonly brokenConstraints?: Readonly<
    Record<string, readonly ResponseConstraint[]>
  >;
  /** Whether the interaction's first control has the focus. */
  readonly focused?: boolean;
  /** Whether the response is only read. */
  readonly readOnly?: boolean;
  /** Whether the interaction stands in right-to-left content. */
  readonly rightToLeft?: boolean;
}

/**
 * An item renderer showing `body`, whose response `RESPONSE` has the
 * cardinality and the base type `declared`, as `story` asks. The focus goes
 * to the first element `control` finds in the shadow root of the component
 * `tagName`, or in what it shows of its content.
 */
export function showInteraction(
  tagName: string,
  body: string,
  declared: readonly [cardinality: string, baseType: string],
  control: string,
  story: InteractionArguments,
): HTMLElement {
  const item = document.createElement("provatia-item");
  item.base = location.origin;
  item.markup = itemMarkup(
    story.rightToLeft === true
      ? `<div dir="rtl" lang="ar">${body}</div>`
      : body,
    `<qti-response-declaration identifier="RESPONSE" cardinality="${declared[0]}" base-type="${declared[1]}"/>`,
  );
  item.responses = story.responses ?? {};
  item.brokenConstraints = story.brokenConstraints ?? {};
  item.readOnly = story.readOnly ?? false;
  if (story.focused === true) {
    focusOnceUpdated(item, (shown) => {
      const component = bodyOf(shown)?.querySelector(tagName);
      return (
        component?.shadowRoot?.querySelector<HTMLElement>(control) ??
        component?.querySelector<HTMLElement>(control)
      );
    });
  }
  return item;
}
