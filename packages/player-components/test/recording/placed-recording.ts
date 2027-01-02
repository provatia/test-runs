/**
 * An item renderer placed in the page showing a recording interaction, and
 * what the interaction shows and says.
 */
import type { ItemKey, QtiValue } from "@provatia/kernel-client";
import { expect } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../samples/items.ts";
import { type ProvatiaItem, ResponseChangedEvent } from "../../src/index.ts";
import { accessibleNodes } from "../accessibility-tree.ts";
import { bodyRoot, placeItem } from "../placed-item.ts";
import { stimulusMarkup } from "../placed-recorded.ts";
import { portableInteraction } from "../portable-custom/placed-interaction.ts";
import { turnedOn } from "../supports.ts";

/** The longest a phase of these tests takes, and more, in milliseconds. */
export const PHASE_MILLISECONDS = 8000;

/**
 * The markup of an item whose recording interaction prepares for
 * `preparation` seconds and records for `response`, after the content
 * `heard`, and has the further `attributes`.
 */
export function recordingItem(
  preparation: number,
  response: number,
  heard = "",
  attributes = "",
): string {
  return itemMarkup(
    `${heard}<qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="${String(preparation)}" data-response-seconds="${String(response)}"${attributes}><qti-prompt>Describe your town.</qti-prompt><qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/><qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>',
  );
}

/** What an item renderer showing a recording interaction is given. */
export interface Recording {
  readonly preparation?: number;
  readonly response?: number;
  readonly pnp?: string;
  /** The supports turned on, by their names. */
  readonly names?: readonly string[];
  /** The content before the interaction, as a media interaction. */
  readonly heard?: string;
  /** The content of a passage that the test shows beside the item. */
  readonly stimulus?: string;
  /** The further attributes of the interaction, as ` data-playback="true"`. */
  readonly attributes?: string;
  readonly responses?: Readonly<Record<string, QtiValue>>;
  readonly states?: Readonly<Record<string, string>>;
  /** The seconds left until the first time limit ends, `Infinity` unless given. */
  readonly secondsLeft?: () => number;
  /** Whether the item view names a module of the content for it. */
  readonly isModuleNamed?: boolean;
  /** The key of the question, which one drawn anew keeps. */
  readonly itemKey?: ItemKey;
}

/**
 * The item renderer placed in the page showing a recording interaction as
 * `recording` asks, the interaction, and the reports it makes, in order.
 */
export async function placeRecording({
  preparation = 1,
  response = 2,
  pnp,
  names = [],
  heard,
  stimulus,
  attributes,
  responses = {},
  states = {},
  secondsLeft = () => Infinity,
  isModuleNamed = false,
  itemKey,
}: Recording = {}): Promise<{
  item: ProvatiaItem;
  component: HTMLElementTagNameMap["provatia-recording-interaction"];
  reported: ResponseChangedEvent[];
}> {
  const item = placeItem(
    recordingItem(preparation, response, heard, attributes),
  );
  item.stimuli =
    stimulus === undefined
      ? []
      : [{ identifier: "talk", markup: stimulusMarkup(stimulus) }];
  item.portableCustomInteractions = isModuleNamed
    ? [
        portableInteraction("forbidden", {
          response_identifier: "RESPONSE",
        }),
      ]
    : [];
  item.itemKey = itemKey;
  item.responses = responses;
  item.states = states;
  item.secondsLeft = secondsLeft;
  item.supports = turnedOn(names, pnp);
  const reported: ResponseChangedEvent[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    reported.push(event);
  });
  await item.updateComplete;
  const component = bodyRoot(item).querySelector(
    "provatia-recording-interaction",
  );
  if (component === null) {
    throw new Error("the item renderer shows no recording interaction");
  }
  return { item, component, reported };
}

/** An answer of `seconds` seconds that a pause has cut short. */
export function cutAfter(
  seconds: number,
): Required<Pick<Recording, "responses" | "states">> {
  return {
    responses: {
      RESPONSE: {
        base: {
          file: { name: "answer.webm", mime: "audio/webm", data: "AAAA" },
        },
      },
    },
    states: { RESPONSE: `cut ${String(seconds)}` },
  };
}

/** What `component` says that it does. */
export function said(component: Element): string {
  return (
    component.shadowRoot
      ?.querySelector(".phase")
      ?.textContent.trim()
      .replaceAll(/\s+/g, " ") ?? ""
  );
}

/** What of `element` assistive technology is given. */
export function told(element: Element | null | undefined): string {
  const given = element?.cloneNode(true) as Element | undefined;
  for (const hidden of given?.querySelectorAll('[aria-hidden="true"]') ?? []) {
    hidden.remove();
  }
  return given?.textContent.trim().replaceAll(/\s+/g, " ") ?? "";
}

/** What the timer of `component` shows, if it shows one. */
export function timer(component: Element): string | undefined {
  return component.shadowRoot
    ?.querySelector('[role="timer"]')
    ?.textContent.trim()
    .replaceAll(/\s+/g, " ");
}

/**
 * Waits until `component` has recorded for a second. A recorder stopped as it
 * starts hands nothing over.
 */
export async function recordASecond(component: Element): Promise<void> {
  const atStart = timer(component);
  await expect
    .poll(() => timer(component), { timeout: PHASE_MILLISECONDS })
    .not.toBe(atStart);
}

/**
 * Waits until the status of `component` says `text`, and returns each thing
 * it said until then, in order.
 */
export async function waitToSay(
  component: Element,
  text: string,
  heard: string[] = [],
): Promise<string[]> {
  let isSaid = false;
  const listen = () => {
    const now = said(component);
    if (heard.at(-1) !== now) {
      heard.push(now);
    }
    isSaid ||= now === text;
  };
  // Each thing said is heard, however soon the next follows it.
  const observer = new MutationObserver(listen);
  if (component.shadowRoot !== null) {
    observer.observe(component.shadowRoot, {
      characterData: true,
      childList: true,
      subtree: true,
    });
  }
  listen();
  try {
    await expect
      .poll(() => isSaid || heard.at(-1), {
        timeout: PHASE_MILLISECONDS,
        interval: 50,
      })
      .toBe(true);
  } finally {
    observer.disconnect();
  }
  return heard;
}

/** The names of the buttons that assistive technology is offered. */
export async function buttons(): Promise<string[]> {
  return (await accessibleNodes())
    .filter(({ role }) => role === "button")
    .map(({ name }) => name);
}

/** What has the focus within `component`. */
export function focused(component: Element): string | undefined {
  return component.shadowRoot?.activeElement?.textContent.trim();
}

/** Presses, by the keyboard alone, the button `name` of `component`. */
export async function press(component: Element, name: string): Promise<void> {
  await expect.poll(buttons).toContain(name);
  for (let tabs = 0; tabs < 5 && focused(component) !== name; tabs += 1) {
    await userEvent.tab();
  }
  expect(focused(component)).toBe(name);
  await userEvent.keyboard("{Enter}");
}
