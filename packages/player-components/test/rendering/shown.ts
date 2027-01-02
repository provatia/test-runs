/**
 * The player as the driver of the rendering fixtures shows it: the item
 * renderer and the test feedback, given what a fixture gives the player, in
 * an element that stands for the host page.
 */
import type { QtiValue, Supports } from "@provatia/kernel-client";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { userEvent } from "vitest/browser";

import {
  ChooseDisplayEvent,
  DisplayOffer,
} from "../../src/accessibility/supports.ts";
import {
  type ActiveSupports,
  initialSupports,
  type ProvatiaItem,
} from "../../src/index.ts";
import "../../src/shell/later-components.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import "../../src/shell/breaks.ts";
import type { Presentation, RenderingFixture } from "./fixtures.ts";

/** The player as the driver shows it in the page. */
export interface Shown {
  /** The element around the player, which stands for the host page. */
  readonly page: HTMLElement;
  /** The item renderer, a new one after a break. */
  readonly item: ProvatiaItem;
}

/**
 * Gives the page the candidate's activation, as the press that starts an
 * attempt gives it, which a browser asks of media that plays on its own.
 */
export async function activatePage(): Promise<void> {
  const start = document.createElement("button");
  start.textContent = "Start";
  document.body.append(start);
  await userEvent.click(start);
  start.remove();
}

/**
 * Shows the control for a break before the item renderer that `current`
 * gives, and carries out what it asks for, as a host does: the screen of the
 * break stands in the place of the item, and `show` shows the item anew.
 */
async function offerBreaks(
  page: HTMLElement,
  current: () => ProvatiaItem,
  show: () => ProvatiaItem,
): Promise<void> {
  const control = document.createElement("provatia-break-control");
  control.locale = ENGLISH;
  control.snapshot = {
    breaks: { state: "none", secondsLeft: undefined },
    state: "in_progress",
    item: undefined,
  };
  page.addEventListener("provatia-take-break", () => {
    const screen = document.createElement("provatia-break");
    screen.locale = ENGLISH;
    screen.snapshot = {
      breaks: { state: "running", secondsLeft: undefined },
      timers: [],
      untilDeliveryEnd: undefined,
      deliveryEndComesFirst: false,
      isConnected: true,
    };
    current().replaceWith(screen);
  });
  page.addEventListener("provatia-return-from-break", () => {
    page.querySelector("provatia-break")?.replaceWith(show());
  });
  page.prepend(control);
  await control.updateComplete;
}

/**
 * Shows the control "Display" before the item renderer, where `supports` name
 * what a candidate chooses in it, and gives `apply` the supports that each
 * choice makes of those `given`, as a host does.
 */
async function offerDisplay(
  page: HTMLElement,
  supports: Supports,
  given: ActiveSupports,
  apply: (chosen: ActiveSupports) => void,
): Promise<void> {
  const offer = new DisplayOffer(supports, given.document);
  if (offer.sizes.length + offer.colors.length === 0) {
    return;
  }
  const control = document.createElement("provatia-display");
  control.locale = ENGLISH;
  control.offer = offer;
  control.addEventListener(ChooseDisplayEvent.type, ({ choice }) => {
    control.choice = choice;
    apply(offer.apply(given.names, choice));
  });
  page.prepend(control);
  await control.updateComplete;
}

/**
 * Shows in the page the item renderer and the test feedback, in English,
 * given what `shown` presents and `responses`, those the session holds as
 * the item is shown, with the candidate's PNP document where `withPnp`,
 * once each has rendered.
 */
export async function show(
  fixture: RenderingFixture,
  shown: Presentation,
  responses: ReadonlyMap<string, QtiValue>,
  withPnp: boolean,
): Promise<Shown> {
  // The page states that the language of its own text is unknown, so that
  // a language the player shows comes from the content.
  const page = document.createElement("div");
  page.setAttribute("lang", "");
  page.innerHTML = fixture.host ?? "";
  const pnp = withPnp ? shown.pnp : undefined;
  let supports =
    pnp === undefined ? undefined : initialSupports(pnp.supports, pnp.document);
  const showItem = () => {
    const item = document.createElement("provatia-item");
    item.locale = ENGLISH;
    item.base = shown.base;
    item.markup = shown.markup;
    item.stimuli = shown.stimuli;
    item.rubricBlocks = shown.rubricBlocks;
    item.portableCustomInteractions = shown.portableCustomInteractions;
    item.brokenConstraints = shown.brokenConstraints;
    item.responses = Object.fromEntries(responses);
    item.readOnly = fixture.subject.review ?? false;
    if (supports !== undefined) {
      item.supports = supports;
      item.catalogCards = shown.catalogCards;
    }
    return item;
  };
  let item = showItem();
  const feedback = document.createElement("provatia-test-feedback");
  feedback.locale = ENGLISH;
  feedback.base = shown.base;
  feedback.feedback = shown.testFeedback;
  page.append(item, feedback);
  document.body.append(page);
  if (pnp !== undefined && supports !== undefined) {
    await offerDisplay(page, pnp.supports, supports, (chosen) => {
      supports = chosen;
      item.supports = chosen;
    });
  }
  if (pnp?.grantsBreaks === true) {
    await offerBreaks(
      page,
      () => item,
      () => (item = showItem()),
    );
  }
  await item.updateComplete;
  await feedback.updateComplete;
  return {
    page,
    get item() {
      return item;
    },
  };
}
