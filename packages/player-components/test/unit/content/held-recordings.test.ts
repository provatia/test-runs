/**
 * Recordings that would start by themselves, for a candidate whose own screen
 * reader speaks as a question is shown.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import "../../../src/shell/later-components.ts";
import { isSounding } from "../../../src/shell/sounding.ts";
import { placeInPage } from "../../placed-item.ts";
import {
  AUDIO,
  autostart,
  countsPlays,
  found,
  pause,
  placeRecorded,
  PLACES,
  playControl,
  recordingOf,
  SCREEN_READER,
  standsAt,
  within,
} from "../../placed-recorded.ts";
import { silence } from "../../silence.ts";
import { turnedOn } from "../../supports.ts";

/** player/rendering#Recording that waits for a screen reader */
test.for(PLACES)(
  "with a screen reader, the recording of %s waits for the candidate, who plays it once",
  async ([, markup, stimulus]) => {
    const { item, media, played, isAsked } = await placeRecorded(
      SCREEN_READER,
      markup,
      { stimulus },
    );
    await pause();
    expect(isAsked()).toBe(false);
    expect([media.paused, media.currentTime, media.autoplay]).toEqual([
      true,
      0,
      false,
    ]);
    expect(played).toEqual([]);
    expect(
      found(
        item,
        (element): element is Element =>
          element.getAttribute("role") === "alert",
      ),
    ).toBeUndefined();

    const page = item.getRootNode() as Document;
    expect(isSounding(page)).toBe(false);
    await userEvent.click(playControl(item) as Element);
    await expect.poll(() => isSounding(page)).toBe(true);
    await expect.poll(() => media.ended).toBe(true);
    expect(isSounding(page)).toBe(false);
    await expect.poll(() => playControl(item)).toBeUndefined();
    // A play this short counts once its end is told of.
    await expect.poll(() => played).toEqual(countsPlays(markup) ? [1] : []);
  },
);

/** The recordings whose control leaves once they play, by their place. */
const IN_CONTENT = PLACES.filter(([, markup]) => !countsPlays(markup));

/** The control in `shown` that has the focus. */
const focusedIn = (shown: Element) =>
  found(shown, (element): element is HTMLElement =>
    element.matches("button:focus, input:focus"),
  );

/** What a screen reader tells of `element` when it has the focus. */
const toldOf = (element: Element | undefined) =>
  element === undefined
    ? "nothing"
    : [
        element.localName,
        element.getAttribute("aria-label") ?? element.textContent.trim(),
        ...element
          .getAttributeNames()
          .filter((name) => /^(aria-|disabled|role)/.test(name))
          .map((name) => `${name}=${element.getAttribute(name) ?? ""}`),
      ].join(" ");

/** The words in `shown` that a screen reader tells wherever the focus is. */
const announcedIn = (shown: Element) =>
  [...within(shown.shadowRoot ?? shown)]
    .filter((element) =>
      element.matches("[role=alert], [role=status], [aria-live]"),
    )
    .map((element) => element.textContent.trim())
    .join(" ");

/** player/rendering#Focus as a recording plays on */
test.for(IN_CONTENT)(
  "with a screen reader, nothing is told while the recording of %s plays, at a second press either, and its control keeps the focus until it ends",
  async ([, markup, stimulus]) => {
    const { item, media } = await placeRecorded(SCREEN_READER, markup, {
      stimulus,
      seconds: 1.5,
    });
    const control = playControl(item);
    const announced = announcedIn(item);
    const begun: string[] = [];
    for (const type of ["playing", "pause", "seeking"]) {
      media.addEventListener(type, () => {
        if (!media.ended) {
          begun.push(type);
        }
      });
    }
    await userEvent.click(control as Element);
    const told = new Set<string>();
    let isPressedAgain = false;
    while (!media.ended) {
      const focused = focusedIn(item);
      expect(focused).toBe(control);
      told.add(toldOf(focused));
      expect(announcedIn(item)).toBe(announced);
      if (!isPressedAgain && media.currentTime > 0.5) {
        isPressedAgain = true;
        await userEvent.keyboard("{Enter}");
      }
      await new Promise(requestAnimationFrame);
    }
    expect([...told]).toEqual([`button ${ENGLISH.strings.media.play}`]);
    expect([isPressedAgain, begun]).toEqual([true, ["playing"]]);

    await expect.poll(() => playControl(item)).toBeUndefined();
    expect(focusedIn(item)?.getAttribute("part")).toBe("volume");
  },
);

/** player/rendering#Focus as a recording plays on */
test("with a screen reader, the control that plays a recording goes once the focus leaves it, and takes the focus nowhere", async () => {
  const { item, media } = await placeRecorded(
    SCREEN_READER,
    itemMarkup(
      `${AUDIO}<p><qti-text-entry-interaction response-identifier="AFTER"/></p>`,
      '<qti-response-declaration identifier="AFTER" cardinality="single" base-type="string"/>',
    ),
    { seconds: 3 },
  );
  playControl(item)?.focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => media.currentTime).toBeGreaterThan(0.3);
  await userEvent.keyboard("{Tab}");
  await expect.poll(() => playControl(item)).toBeUndefined();
  const word = focusedIn(item);
  expect(word?.localName).toBe("input");
  expect(word?.getAttribute("part")).not.toBe("volume");
  expect(media.paused).toBe(false);
  await expect.poll(() => media.ended).toBe(true);
  expect(focusedIn(item)).toBe(word);
});

/** player/rendering#Recording with the browser's controls that waits */
test.for([
  [SCREEN_READER, true],
  [[], false],
] as const)(
  "with the supports %j, whether a recording with the browser's controls waits is %s",
  async ([names, waits]) => {
    const { media } = await placeRecorded(
      names,
      itemMarkup('<audio src="/orbit.wav" autoplay="true" controls="true"/>'),
      { seconds: 3 },
    );
    if (waits) {
      await pause();
      expect(media.currentTime).toBe(0);
    } else {
      await expect.poll(() => media.currentTime).toBeGreaterThan(0);
    }
    expect([media.controls, media.autoplay]).toEqual([true, !waits]);
    await media.play();
    await expect.poll(() => media.currentTime).toBeGreaterThan(0);
  },
);

/** player/rendering#Recording without a screen reader */
test.for(PLACES.filter(([, markup]) => !markup.includes('"none"')))(
  "without a support, the recording of %s starts by itself",
  async ([, markup, stimulus]) => {
    const { media, isAsked } = await placeRecorded([], markup, { stimulus });
    // The play of an interaction ends as the stand-in takes the file's place.
    await expect.poll(() => isAsked() || media.currentTime > 0).toBe(true);
  },
);

/** player/rendering#Recording that waits, heard twice */
test("with a screen reader, a recording that loop has play twice waits for the first play alone", async () => {
  const { item, media, played } = await placeRecorded(
    SCREEN_READER,
    autostart('max-plays="2" loop="true"'),
  );
  await pause();
  expect([media.paused, played]).toEqual([true, []]);
  await userEvent.click(playControl(item) as Element);
  await expect.poll(() => played).toEqual([1, 2]);
});

/** player/rendering#Recording that waits after a break */
test.for(PLACES)(
  "with a screen reader, the recording of %s waits again after a break, and goes on where it stood",
  async ([, markup, stimulus]) => {
    const { item, media, played } = await placeRecorded(SCREEN_READER, markup, {
      stimulus,
      seconds: 5,
    });
    await userEvent.click(playControl(item) as Element);
    await expect.poll(() => media.currentTime).toBeGreaterThan(0.3);
    const counted = countsPlays(markup) ? [1] : [];
    // A play counts once it has been heard for a moment.
    await expect.poll(() => played).toEqual(counted);
    const paused = nextEvent(media, "pause");
    item.remove();
    await paused;
    const reached = media.currentTime;
    document.body.append(item);
    await pause();
    expect(standsAt(media, reached)).toBe(true);

    await userEvent.click(playControl(item) as Element);
    await expect.poll(() => media.currentTime).toBeGreaterThan(reached);
    expect(played).toEqual(counted);
  },
);

/** player/rendering#Recording that waits, page loaded anew */
test("with a screen reader, a recording whose only play was counted before the page was loaded anew neither plays nor counts again", async () => {
  const { item, media, played, isAsked } = await placeRecorded(
    SCREEN_READER,
    autostart('max-plays="1"'),
    { responses: { RESPONSE: { base: { integer: 1 } } } },
  );
  await pause();
  expect(isAsked()).toBe(false);
  expect([media.paused, media.currentTime]).toEqual([true, 0]);
  const play = found(item, (element): element is HTMLButtonElement =>
    element.matches("[data-play]"),
  );
  expect(play?.getAttribute("aria-disabled")).toBe("true");
  play?.click();
  await pause();
  expect([isAsked(), played]).toEqual([false, []]);
});

/** player/rendering#Recording that waits for a screen reader */
test.for([
  [SCREEN_READER, true],
  [[], false],
] as const)(
  "with the supports %j, whether the recording of a feedback waits is %s",
  async ([names, waits]) => {
    const feedback = document.createElement("provatia-modal-feedback");
    feedback.base = "https://kernel.example";
    feedback.supports = turnedOn(names);
    feedback.markup = itemMarkup(
      "<p>Question 1</p>",
      "",
      `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="heard"><qti-content-body>${AUDIO}</qti-content-body></qti-modal-feedback>`,
    );
    placeInPage(feedback);
    await userEvent.click(document.body);
    const media = await recordingOf(feedback);
    expect(media.autoplay).toBe(!waits);
    media.src = silence(0.3);
    if (waits) {
      await pause();
      expect(media.currentTime).toBe(0);
      await userEvent.click(playControl(feedback) as Element);
    }
    await expect.poll(() => media.ended).toBe(true);
  },
);
