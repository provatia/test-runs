/**
 * The recordings of a question that a submission leaves open, and that is drawn
 * anew with a hint or a feedback, wherever in the question they stand.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import type { ItemKey, ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { MediaPlayedEvent, type ProvatiaItem } from "../../../src/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import {
  AUDIO,
  autostart,
  countsPlays,
  found,
  openFeedback,
  pause,
  placeRecorded,
  PLACES,
  playControl,
  recordingOf,
  SCREEN_READER,
  standsAt,
  suspension,
  waitsForPress,
  within,
} from "../../placed-recorded.ts";

const SECONDS = 6;

/** `markup`, with the `words` that a submission has the question show. */
const withHint = (markup: string, words: string) =>
  markup.replace("<qti-item-body>", `<qti-item-body><p>${words}</p>`);

/**
 * Places a question, as `placeRecorded` does, whose recording plays, and what
 * the browser tells of the recording from then on.
 */
async function placePlaying(
  names: readonly string[],
  markup: string,
  stimulus?: string,
  seconds = SECONDS,
) {
  const placed = await placeRecorded(names, markup, {
    stimulus,
    seconds,
    itemKey: "I1" as ItemKey,
  });
  const { item, media } = placed;
  // As its host does with each play that is saved.
  item.addEventListener(MediaPlayedEvent.type, ({ plays }) => {
    item.responses = {
      ["RESPONSE" as ResponseId]: { base: { integer: plays } },
    };
  });
  // The silence stands in for the file that the content names.
  const file = /<audio src="([^"]+)"/.exec(markup.concat(stimulus ?? ""))?.[1];
  media.getAttribute = (name) =>
    name === "src"
      ? new URL(file ?? "", item.base).href
      : Element.prototype.getAttribute.call(media, name);
  await expect
    .poll(() => {
      if (media.paused) {
        playControl(item)?.click();
      }
      return media.currentTime;
    })
    .toBeGreaterThan(0.3);
  await expect
    .poll(() => placed.played)
    .toEqual(countsPlays(markup) ? [1] : []);
  const told: string[] = [];
  for (const type of ["pause", "seeking", "emptied", "ended"]) {
    media.addEventListener(type, () => told.push(type));
  }
  return { ...placed, told };
}

/** The recordings that `item` shows. */
const recordingsIn = (item: ProvatiaItem) =>
  [...within(item.shadowRoot ?? item)].filter(
    (element) => element instanceof HTMLAudioElement,
  );

/** Gives `item` the markup of the same question, and waits until it shows it. */
async function draw(item: ProvatiaItem, markup: string) {
  item.markup = markup;
  await item.updateComplete;
  await expect
    .poll(() => bodyRoot(item).querySelector("p")?.textContent)
    .toBe(/<p>(.*?)<\/p>/.exec(markup)?.[1]);
}

/** Each place of a recording, without a support and with a screen reader. */
const PLACED = PLACES.flatMap(([place, markup, stimulus]) =>
  ([[], SCREEN_READER] as const).map(
    (names) => [names, place, markup, stimulus] as const,
  ),
);

/** player/rendering#Hint while a recording plays */
test.for(PLACED)(
  "with the supports %j, the recording of %s plays on through two submissions that leave the question open",
  async ([names, , markup, stimulus]) => {
    const { item, media, played, told } = await placePlaying(
      names,
      markup,
      stimulus,
    );
    for (const words of ["Try again.", "Listen to the end."]) {
      const reached = media.currentTime;
      await draw(item, withHint(markup, words));
      expect(recordingsIn(item)).toEqual([media]);
      await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
    }
    expect([media.paused, told]).toEqual([false, []]);
    expect(played).toEqual(countsPlays(markup) ? [1] : []);
    // Its volume is still set beside it, once.
    expect(
      [...within(item.shadowRoot ?? item)].filter(
        ({ localName }) => localName === "provatia-volume-control",
      ),
    ).toHaveLength(1);
  },
);

/** player/rendering#Check, dialog, and pause at once */
test.for(PLACED)(
  "with the supports %j, the recording of %s stands still from a check whose feedback is a dialog, through a pause, until that is closed, and goes on where it stood",
  async ([names, , markup, stimulus]) => {
    const { item, media, played } = await placePlaying(names, markup, stimulus);
    const paused = nextEvent(media, "pause");
    const drawn = draw(item, withHint(markup, "Try again."));
    const close = await openFeedback();
    const resume = await suspension(item);
    await drawn;
    await paused;
    const reached = media.currentTime;
    await resume();
    await pause();
    expect(recordingsIn(item)).toEqual([media]);
    expect(playControl(item)).toBeUndefined();
    expect(standsAt(media, reached)).toBe(true);

    await close();
    if (waitsForPress(names, markup)) {
      await pause();
      expect(media.paused).toBe(true);
      await userEvent.click(playControl(item) as Element);
    }
    await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
    expect(media.currentTime).toBeLessThan(reached + 3);
    expect(played).toEqual(countsPlays(markup) ? [1] : []);
  },
);

/** player/rendering#Submission after a recording was heard */
test.for(PLACES)(
  "a submission after the recording of %s has ended does not start it again",
  async ([, markup, stimulus]) => {
    const { item, media, played } = await placePlaying([], markup, stimulus, 1);
    await expect.poll(() => media.ended).toBe(true);
    await draw(item, withHint(markup, "Try again."));
    await pause();
    const [shown, ...others] = recordingsIn(item);
    expect([shown === media, others]).toEqual([true, []]);
    // A play would take it back to its start.
    expect(media.ended).toBe(true);
    expect(played).toEqual(countsPlays(markup) ? [1] : []);
    expect(playControl(item)).toBeUndefined();
  },
);

/** player/rendering#Hint while a recording plays */
test("a recording that the candidate paused stays paused where it stood, and its interaction plays it on", async () => {
  const markup = autostart('max-plays="1"');
  const { item, media, played } = await placePlaying([], markup);
  const paused = nextEvent(media, "pause");
  await userEvent.click(
    found(item, (element): element is HTMLElement =>
      element.matches("[data-play]"),
    ) as Element,
  );
  await paused;
  const reached = media.currentTime;
  await draw(item, withHint(markup, "Try again."));
  await pause();
  expect(standsAt(media, reached)).toBe(true);
  await userEvent.click(playControl(item) as Element);
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached);
  expect(played).toEqual([1]);
});

/** player/rendering#Next question with the same recording */
test.for(PLACES.filter(([place]) => place !== "a stimulus"))(
  "the next question begins the same recording of %s anew",
  async ([, markup]) => {
    const { item, media } = await placePlaying([], markup);
    item.itemKey = "I2" as ItemKey;
    item.markup = markup;
    await item.updateComplete;
    await expect.poll(() => recordingsIn(item)[0]).not.toBe(media);
    await expect.poll(() => media.paused).toBe(true);
  },
);

/** player/rendering#Hint in the prompt of a recording */
test("a hint in the prompt of a media interaction is shown, and the recording plays on", async () => {
  const asked = (words: string) =>
    autostart('max-plays="1"').replace(
      '<audio src="',
      `<qti-prompt><p>${words}</p></qti-prompt><audio src="`,
    );
  const { item, media, told } = await placePlaying([], asked("Listen."));
  await draw(item, asked("Listen for the year."));
  expect(recordingsIn(item)).toEqual([media]);
  await pause();
  expect([media.paused, told]).toEqual([false, []]);
});

/** player/rendering#Feedback with the same recording */
test("a feedback above a recording that offers the same file again has one of its own, and that of the question plays on in its place", async () => {
  const { item, media, told } = await placePlaying(
    [],
    itemMarkup(`<p>One</p><div>${AUDIO}</div>`),
  );
  const reached = media.currentTime;
  await draw(
    item,
    itemMarkup(
      `<p>Two</p><qti-feedback-block outcome-identifier="FEEDBACK" show-hide="show" identifier="hint"><qti-content-body><div>${AUDIO.replace("/>", ' controls="true"/>')}</div></qti-content-body></qti-feedback-block><div>${AUDIO}</div>`,
    ),
  );
  const [offered, own, ...others] = recordingsIn(item);
  expect([offered === media, own === media, others]).toEqual([false, true, []]);
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
  expect(told).toEqual([]);
});

/** player/rendering#Other recording after a submission */
test("a question that shows another recording after a submission plays that one, and the first falls silent", async () => {
  const markup = itemMarkup(`<p>One</p>${AUDIO}`);
  const { item, media } = await placePlaying([], markup);
  await draw(
    item,
    itemMarkup('<p>Two</p><audio src="/moon.wav" autoplay="true"/>'),
  );
  const [shown, ...others] = recordingsIn(item);
  expect([shown === media, others]).toEqual([false, []]);
  await expect.poll(() => media.paused).toBe(true);
});

/** player/rendering#Hint while a recording plays */
test("a recording that stands still as a hint comes takes the renewed address of its file", async () => {
  const granted = (grant: string) =>
    autostart('max-plays="1"')
      .replace('autostart="true"', 'autostart="false"')
      .replace("/tone.wav", `/v1/assets/${grant}/root/tone.wav`);
  const item = placeItem(granted("grant-1"));
  item.itemKey = "I1" as ItemKey;
  await item.updateComplete;
  const media = await recordingOf(item);
  await draw(item, withHint(granted("grant-2"), "Try again."));
  expect(recordingsIn(item)).toEqual([media]);
  await expect.poll(() => media.src).toContain("/v1/assets/grant-2/root/");
});
