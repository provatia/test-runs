/**
 * Recordings that would start by themselves, for a candidate whose own screen
 * reader speaks as a question is shown.
 */
import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue } from "@provatia/kernel-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { MediaPlayedEvent } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import "../../../src/shell/later-components.ts";
import { placeInPage, placeItem } from "../../placed-item.ts";
import { silence } from "../../silence.ts";
import { turnedOn } from "../../supports.ts";

const SCREEN_READER = ["spoken"];

const PLAYS =
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>';

/** An audio of a media interaction with `attributes`, which starts by itself. */
const autostart = (attributes = "") =>
  itemMarkup(
    `<qti-media-interaction response-identifier="RESPONSE" autostart="true" ${attributes}><audio src="/tone.wav" autoplay="true"/></qti-media-interaction>`,
    PLAYS,
  );

const AUDIO = '<audio src="/orbit.wav" autoplay="true"/>';

const STIMULUS = `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="talk" title="Talk" xml:lang="en"><qti-stimulus-body>${AUDIO}</qti-stimulus-body></qti-assessment-stimulus>`;

/** The places of a recording that starts by itself, by their content. */
const PLACES = [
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
  ["a stimulus", itemMarkup("<p>Question 1</p>"), STIMULUS],
] as const;

/** Whether the plays of the recording of `markup` are counted. */
const countsPlays = (markup: string) =>
  markup.includes("qti-media-interaction");

/** Every element beneath `root`, those of shadow roots included. */
function* within(root: ParentNode): Generator<Element> {
  for (const element of root.querySelectorAll("*")) {
    yield element;
    if (element.shadowRoot) {
      yield* within(element.shadowRoot);
    }
  }
}

/** What `is` finds in `shown`. */
function found<Found extends Element>(
  shown: Element,
  is: (element: Element) => element is Found,
): Found | undefined {
  return [...within(shown.shadowRoot ?? shown)].find(is);
}

/** The recording in `shown`, once it is there. */
async function recordingOf(shown: Element): Promise<HTMLAudioElement> {
  const recording = () =>
    found(shown, (element) => element instanceof HTMLAudioElement);
  await expect.poll(recording).toBeDefined();
  const media = recording();
  if (media === undefined) {
    throw new Error("no recording is shown");
  }
  return media;
}

/** The control in `shown` that plays the recording, if there is one. */
const playControl = (shown: Element) =>
  found(
    shown,
    (element): element is HTMLButtonElement =>
      element instanceof HTMLButtonElement &&
      element.textContent.trim() === ENGLISH.strings.media.play &&
      element.getAttribute("aria-disabled") !== "true",
  );

/**
 * An item of `markup`, with `stimulus`, for a candidate who has the supports
 * `names`, in a page that may start media by itself; its recording, of
 * `seconds`, the plays it counts, and whether the page asked to play it.
 */
async function placeRecorded(
  names: readonly string[],
  markup: string,
  {
    stimulus,
    seconds = 0.3,
    responses = {},
  }: {
    readonly stimulus?: string | undefined;
    readonly seconds?: number;
    readonly responses?: Readonly<Record<string, QtiValue>>;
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
  item.markup = markup;
  await item.updateComplete;
  const media = await recordingOf(item);
  // The file is not served; silence stands in for it.
  media.src = silence(seconds);
  const isAsked = () => play.mock.contexts.includes(media);
  return { item, media, played, isAsked };
}

/** Longer than a recording takes to begin. */
const pause = () => new Promise((resolve) => setTimeout(resolve, 400));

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

    await userEvent.click(playControl(item) as Element);
    await expect.poll(() => media.ended).toBe(true);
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

/** player/rendering#Focus as a recording that waited plays */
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

/** player/rendering#Focus as a recording that waited plays */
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

/** player/rendering#Focus as a recording that waited plays */
test("with a screen reader, the focus keeps its place as a recording ends where only the device sets the volume", async () => {
  // Stands in for WebKit on an iPhone, which says so of its media.
  const mocks = [
    vi.spyOn(CSS, "supports").mockReturnValue(true),
    vi.spyOn(HTMLMediaElement.prototype, "matches").mockReturnValue(true),
  ];
  onTestFinished(() => mocks.forEach((mock) => mock.mockRestore()));
  const { item, media } = await placeRecorded(
    SCREEN_READER,
    itemMarkup(
      `<p><qti-text-entry-interaction response-identifier="BEFORE"/></p>${AUDIO}<p><qti-text-entry-interaction response-identifier="AFTER"/></p>`,
      '<qti-response-declaration identifier="BEFORE" cardinality="single" base-type="string"/><qti-response-declaration identifier="AFTER" cardinality="single" base-type="string"/>',
    ),
  );
  playControl(item)?.focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => media.ended).toBe(true);
  await expect.poll(() => playControl(item)).toBeUndefined();
  expect(focusedElement()).not.toBe(document.body);

  await userEvent.keyboard("{Tab}");
  expect(
    focusedElement()?.closest("[data-response-identifier]") ??
      (focusedElement()?.getRootNode() as ShadowRoot).host,
  ).toHaveProperty("dataset.responseIdentifier", "AFTER");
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
    await pause();
    expect([media.controls, media.autoplay, media.currentTime > 0]).toEqual([
      true,
      !waits,
      !waits,
    ]);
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
    item.remove();
    await expect.poll(() => media.paused).toBe(true);
    const reached = media.currentTime;
    document.body.append(item);
    await pause();
    expect([media.paused, media.currentTime]).toEqual([true, reached]);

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
    await pause();
    expect(media.currentTime > 0).toBe(!waits);
    if (waits) {
      await userEvent.click(playControl(feedback) as Element);
      await expect.poll(() => media.ended).toBe(true);
    }
  },
);
