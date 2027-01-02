/**
 * The recordings of a question while the attempt stands still, and while the
 * dialog of a feedback lies over it, wherever in the question they stand.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import {
  AUDIO,
  autostart,
  countsPlays,
  openFeedback,
  pause,
  placeFeedback,
  placeRecorded,
  PLACES,
  playControl,
  playControls,
  recordingOf,
  SCREEN_READER,
  standsAt,
  suspension,
  waitsForPress,
} from "../../placed-recorded.ts";
import { silence } from "../../silence.ts";

/** How the attempt comes to stand still, and goes on, by what `item` is told. */
const STANDSTILLS = [
  ["a pause", suspension],
  ["the dialog of a feedback", openFeedback],
] as const;

/** Each place of a recording, without a support and with a screen reader. */
const PLACED = PLACES.flatMap(([place, markup, stimulus]) =>
  ([[], SCREEN_READER] as const).map(
    (names) => [names, place, markup, stimulus] as const,
  ),
);

for (const [standstill, begin] of STANDSTILLS) {
  /**
   * player/rendering#Recording that plays as the attempt is paused
   * player/rendering#Recording beneath the dialog of a feedback
   */
  test.for(PLACED)(
    `at ${standstill}, with the supports %j, the recording of %s stops, nothing plays it, and it goes on where it stood`,
    async ([names, , markup, stimulus]) => {
      const { item, media, played } = await placeRecorded(names, markup, {
        stimulus,
        seconds: 6,
      });
      await expect
        .poll(() => {
          const control = playControl(item);
          if (media.paused) {
            control?.click();
          }
          return media.currentTime;
        })
        .toBeGreaterThan(0.3);
      const counted = countsPlays(markup) ? [1] : [];
      await expect.poll(() => played).toEqual(counted);

      const paused = nextEvent(media, "pause");
      const goOn = await begin(item);
      await paused;
      const reached = media.currentTime;
      await expect.poll(() => playControl(item)).toBeUndefined();
      // As a key of the keyboard, or of a headset, has the browser play it.
      await media.play().catch(() => undefined);
      await pause();
      expect(media.paused).toBe(true);
      // The browser tells of a play once it has begun.
      expect(media.currentTime - reached).toBeLessThan(0.15);

      await goOn();
      if (waitsForPress(names, markup)) {
        await pause();
        expect(media.paused).toBe(true);
        await userEvent.click(playControl(item) as Element);
      }
      await expect.poll(() => media.paused).toBe(false);
      // WebKit played one on from 0.068 s before the place it had told.
      expect(media.currentTime).toBeGreaterThan(reached - 0.1);
      await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
      expect(media.currentTime).toBeLessThan(reached + 3);
      expect(played).toEqual(counted);
    },
  );
}

/** player/rendering#Recording with the browser's controls at a pause */
test.for([
  '<audio src="/orbit.wav" controls="true"/>',
  '<video src="/orbit.wav" controls="true"/>',
  '<object data="/orbit.wav" type="audio/wav">Orbit</object>',
])(
  "at a pause, %s stops, its own controls play nothing, and they play it on afterwards",
  async (markup) => {
    const item = placeItem(itemMarkup(markup));
    await item.updateComplete;
    await userEvent.click(item);
    const media =
      bodyRoot(item).querySelector<HTMLMediaElement>("audio, video");
    if (media === null) {
      throw new Error("the item shows no media");
    }
    media.src = silence(6);
    await expect
      .poll(() => customElements.get("provatia-volume-control"))
      .toBeDefined();
    await media.play();
    await expect.poll(() => media.currentTime).toBeGreaterThan(0.3);
    const goOn = await suspension(item);
    expect(media.paused).toBe(true);
    const reached = media.currentTime;
    await media.play().catch(() => undefined);
    await pause();
    expect([media.paused, media.currentTime - reached < 0.15]).toEqual([
      true,
      true,
    ]);
    await goOn();
    await pause();
    expect(media.paused).toBe(true);
    await media.play();
    await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
  },
);

/** player/rendering#Question opened during a pause */
test.for<readonly [place: string, markup: string, stimulus?: string]>([
  ...PLACES,
  [
    "the body, with the browser's controls,",
    itemMarkup(AUDIO.replace("/>", ' controls="true"/>')),
  ],
])(
  "opened during a pause, the recording of %s begins once the attempt goes on",
  async ([, markup, stimulus]) => {
    const item = placeItem(itemMarkup("<p>Before</p>"));
    await item.updateComplete;
    await userEvent.click(item);
    const goOn = await suspension(item);
    item.stimuli =
      stimulus === undefined ? [] : [{ identifier: "talk", markup: stimulus }];
    item.markup = markup;
    await item.updateComplete;
    const media = await recordingOf(item);
    media.src = silence(6);
    await pause();
    expect(media.paused).toBe(true);
    // The browser may begin it before it is stopped.
    expect(media.currentTime).toBeLessThan(0.15);
    expect(playControl(item)).toBeUndefined();

    await goOn();
    if (markup.includes('controls="none"')) {
      await expect.poll(() => playControl(item)).toBeDefined();
      await userEvent.click(playControl(item) as Element);
    }
    await expect.poll(() => media.currentTime).toBeGreaterThan(0.2);
  },
);

/** player/rendering#Recording taken out of the page as a pause begins */
test.for(PLACES)(
  "back in the page during a pause that began while it was out of it, the recording of %s stands still, its control unavailable, and goes on after it",
  async ([, markup, stimulus]) => {
    const { item, media, played } = await placeRecorded([], markup, {
      stimulus,
      seconds: 6,
    });
    await expect
      .poll(() => {
        if (media.paused) {
          playControl(item)?.click();
        }
        return media.currentTime;
      })
      .toBeGreaterThan(0.3);
    const paused = nextEvent(media, "pause");
    item.remove();
    await paused;
    const reached = media.currentTime;
    const goOn = await suspension(item);
    document.body.append(item);
    onTestFinished(() => item.remove());
    await pause();
    expect(standsAt(media, reached)).toBe(true);
    const control = playControls(item);
    expect(control.map((play) => play.getAttribute("aria-disabled"))).toEqual([
      "true",
    ]);

    await goOn();
    if (waitsForPress([], markup)) {
      await userEvent.click(playControl(item) as Element);
    }
    await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
    // It counts as the browser next tells where the recording stands.
    await expect.poll(() => played).toEqual(countsPlays(markup) ? [1] : []);
  },
);

/** player/rendering#Recording of a feedback at a pause */
test("the recording of a feedback plays while its dialog is open, stops at a pause, and goes on after it", async () => {
  const { feedback } = await placeFeedback(AUDIO);
  await userEvent.click(document.body);
  const media = await recordingOf(feedback);
  media.src = silence(6);
  await expect
    .poll(() => {
      if (media.paused) {
        playControl(feedback)?.click();
      }
      return media.currentTime;
    })
    .toBeGreaterThan(0.3);
  feedback.suspended = true;
  await feedback.updateComplete;
  expect(media.paused).toBe(true);
  const reached = media.currentTime;
  await pause();
  expect(media.currentTime).toBeCloseTo(reached, 1);
  feedback.suspended = false;
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
});

/** player/rendering#Feedback closed while its recording plays */
test.for([AUDIO, AUDIO.replace("/>", ' controls="true"/>')])(
  "%s of a feedback falls silent as its dialog closes, and goes on where it stood as a submission opens that anew",
  async (audio) => {
    const { feedback, close } = await placeFeedback(audio);
    await userEvent.click(document.body);
    const media = await recordingOf(feedback);
    media.src = silence(6);
    await expect
      .poll(async () => {
        if (media.paused) {
          await media.play().catch(() => undefined);
        }
        return media.currentTime;
      })
      .toBeGreaterThan(0.3);
    close();
    await expect.poll(() => media.paused).toBe(true);
    const reached = media.currentTime;
    await media.play().catch(() => undefined);
    await pause();
    expect(media.paused).toBe(true);
    expect(media.currentTime - reached).toBeLessThan(0.15);

    feedback.submissions += 1;
    await feedback.updateComplete;
    if (media.controls) {
      await media.play();
    }
    await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
  },
);

/** player/rendering#Recordings held from the middle of a question on */
test.for(PLACES.filter(([, markup]) => !countsPlays(markup)))(
  "turned on while the recording of %s plays, the support has it wait after a break and after a pause",
  async ([, markup, stimulus]) => {
    const { item, media } = await placeRecorded([], markup, {
      stimulus,
      seconds: 6,
    });
    await expect
      .poll(() => {
        if (media.paused) {
          playControl(item)?.click();
        }
        return media.currentTime;
      })
      .toBeGreaterThan(0.3);
    item.supports = { ...item.supports, names: new Set(SCREEN_READER) };
    await item.updateComplete;
    expect(media.paused).toBe(false);

    item.remove();
    await expect.poll(() => media.paused).toBe(true);
    document.body.append(item);
    onTestFinished(() => item.remove());
    await pause();
    expect(media.paused).toBe(true);
    await userEvent.click(playControl(item) as Element);
    await expect.poll(() => media.paused).toBe(false);

    const goOn = await suspension(item);
    await goOn();
    await pause();
    expect(media.paused).toBe(true);
    await userEvent.click(playControl(item) as Element);
    await expect.poll(() => media.paused).toBe(false);
  },
);

test("a delay before the play of a media interaction that the pause cuts off does not play it", async () => {
  const { item, media, played } = await placeRecorded(
    [],
    autostart('max-plays="1" data-qti-pause-duration="1"'),
    { seconds: 6 },
  );
  const goOn = await suspension(item);
  await new Promise((resolve) => setTimeout(resolve, 1500));
  expect([media.paused, played]).toEqual([true, []]);
  await goOn();
});
