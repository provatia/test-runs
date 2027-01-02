/**
 * An item that holds a recording which starts by itself, in each place that
 * content has for one, placed in a page that may start media.
 */
import type { ItemKey, QtiValue } from "@provatia/kernel-client";
import { expect, onTestFinished, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../samples/items.ts";
import { MediaPlayedEvent, type ProvatiaItem } from "../src/index.ts";
import { ENGLISH } from "../src/locales/index.ts";
import "../src/shell/later-components.ts";
import { placeInPage, placeItem } from "./placed-item.ts";
import { silence } from "./silence.ts";
import { turnedOn } from "./supports.ts";

/** The supports of a candidate whose screen reader speaks. */
export const SCREEN_READER = ["spoken"];

const PLAYS =
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>';

/** An audio of a media interaction with `attributes`, which starts by itself. */
export const autostart = (attributes = "") =>
  itemMarkup(
    `<qti-media-interaction response-identifier="RESPONSE" autostart="true" ${attributes}><audio src="/tone.wav" autoplay="true"/></qti-media-interaction>`,
    PLAYS,
  );

/** An audio of the text that starts by itself, and shows no controls. */
export const AUDIO = '<audio src="/orbit.wav" autoplay="true"/>';

/** The markup of a passage of a test that holds `content`. */
export const stimulusMarkup = (content: string) =>
  `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="talk" title="Talk" xml:lang="en"><qti-stimulus-body>${content}</qti-stimulus-body></qti-assessment-stimulus>`;

/** The places of a recording that starts by itself, by their content. */
export const PLACES = [
  ["a media interaction", autostart('max-plays="1"')],
  [
    "a media interaction that offers no pause",
    autostart('max-plays="1" data-qti-media-player-controls="none"'),
  ],
  ["the body", itemMarkup(AUDIO)],
  [
    "the prompt of an interaction",
    itemMarkup(
      `<qti-text-entry-interaction response-identifier="WORD"/><qti-extended-text-interaction response-identifier="RESPONSE"><qti-prompt>${AUDIO}</qti-prompt></qti-extended-text-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/><qti-response-declaration identifier="WORD" cardinality="single" base-type="string"/>',
    ),
  ],
  ["a stimulus", itemMarkup("<p>Question 1</p>"), stimulusMarkup(AUDIO)],
] as const;

/** Whether the plays of the recording of `markup` are counted. */
export const countsPlays = (markup: string) =>
  markup.includes("qti-media-interaction");

/** Every element beneath `root`, those of shadow roots included. */
export function* within(root: ParentNode): Generator<Element> {
  for (const element of root.querySelectorAll("*")) {
    yield element;
    if (element.shadowRoot) {
      yield* within(element.shadowRoot);
    }
  }
}

/** What `is` finds in `shown`. */
export function found<Found extends Element>(
  shown: Element,
  is: (element: Element) => element is Found,
): Found | undefined {
  return [...within(shown.shadowRoot ?? shown)].find(is);
}

/** The recording in `shown`, once it is there. */
export async function recordingOf(shown: Element): Promise<HTMLAudioElement> {
  const recording = () =>
    found(shown, (element) => element instanceof HTMLAudioElement);
  await expect.poll(recording).toBeDefined();
  const media = recording();
  if (media === undefined) {
    throw new Error("no recording is shown");
  }
  return media;
}

/** The controls in `shown` that play a recording, unavailable ones included. */
export const playControls = (shown: Element) =>
  [...within(shown.shadowRoot ?? shown)].filter(
    (element): element is HTMLButtonElement =>
      element instanceof HTMLButtonElement &&
      element.textContent.trim() === ENGLISH.strings.media.play,
  );

/** The control in `shown` that plays the recording, if there is one. */
export const playControl = (shown: Element) =>
  playControls(shown).find(
    (control) => control.getAttribute("aria-disabled") !== "true",
  );

/**
 * An item of `markup`, with `stimulus`, for a candidate who has the supports
 * `names`, in a page that may start media by itself; its recording, of
 * `seconds`, the plays it counts, and whether the page asked to play it.
 */
export async function placeRecorded(
  names: readonly string[],
  markup: string,
  {
    stimulus,
    seconds = 0.3,
    responses = {},
    itemKey,
  }: {
    readonly stimulus?: string | undefined;
    readonly seconds?: number;
    readonly responses?: Readonly<Record<string, QtiValue>>;
    readonly itemKey?: ItemKey;
  } = {},
) {
  const play = vi.spyOn(HTMLMediaElement.prototype, "play");
  onTestFinished(() => play.mockRestore());
  const item = placeItem(itemMarkup("<p>Before</p>"));
  await item.updateComplete;
  await userEvent.click(item);
  item.supports = turnedOn(names);
  const played: number[] = [];
  item.addEventListener(MediaPlayedEvent.type, ({ plays }) => {
    played.push(plays);
  });
  item.stimuli =
    stimulus === undefined ? [] : [{ identifier: "talk", markup: stimulus }];
  item.responses = responses;
  item.itemKey = itemKey;
  item.markup = markup;
  await item.updateComplete;
  const media = await recordingOf(item);
  // The file is not served; silence stands in for it.
  media.src = silence(seconds);
  const isAsked = () => play.mock.contexts.includes(media);
  return { item, media, played, isAsked };
}

/**
 * Whether `media` stands still at `reached`, read once its `pause` event had
 * come, to 10 ms. In WebKit the place read before that event was up to 0.12 s
 * short, and one read after it moved by 1 ms, in 1 pause of 90.
 */
export const standsAt = (media: HTMLMediaElement, reached: number) =>
  media.paused && Math.abs(media.currentTime - reached) < 0.01;

/** Longer than a recording takes to begin. */
export const pause = () => new Promise((resolve) => setTimeout(resolve, 400));

/** Whether the candidate has the recording go on, by their press. */
export const waitsForPress = (names: readonly string[], markup: string) =>
  names.length > 0 ||
  (countsPlays(markup) && !markup.includes('controls="none"'));

/** Suspends the attempt that shows `item`; what is returned resumes it. */
export async function suspension(
  item: ProvatiaItem,
): Promise<() => Promise<unknown>> {
  const turn = async (isSuspended: boolean) => {
    item.readOnly = isSuspended;
    item.suspended = isSuspended;
    await item.updateComplete;
  };
  await turn(true);
  return () => turn(false);
}

/** A feedback in the page, its dialog open, that holds `content`. */
export async function placeFeedback(content: string) {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.base = "https://kernel.example";
  feedback.markup = itemMarkup(
    "<p>Question 1</p>",
    "",
    `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="hint"><qti-content-body>${content}</qti-content-body></qti-modal-feedback>`,
  );
  placeInPage(feedback);
  const dialog = () => feedback.shadowRoot?.querySelector("dialog");
  await expect.poll(() => dialog()?.open).toBe(true);
  return { feedback, close: () => dialog()?.close() };
}

/** Opens a feedback over the page; what is returned closes it. */
export async function openFeedback(): Promise<() => Promise<unknown>> {
  const { feedback, close } = await placeFeedback("<p>Listen again.</p>");
  return async () => {
    close();
    await feedback.updateComplete;
  };
}
