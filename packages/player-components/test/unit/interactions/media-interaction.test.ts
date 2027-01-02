import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { eventWithinWait } from "@provatia/kernel-testing/waits";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { DisplayOffer } from "../../../src/accessibility/display-offer.ts";
import { initialSupports, MediaPlayedEvent } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import {
  directionOf,
  partOf,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";
import { silence } from "../../silence.ts";

/** How a media interaction of a test is declared and shown. */
interface MediaPlacement {
  readonly seconds?: number;
  readonly autostart?: boolean;
  /** The interaction's attributes besides these and its response. */
  readonly attributes?: string;
  /** The audio element's attributes besides its file. */
  readonly audio?: string;
  readonly shown?: Placement;
}

/**
 * A media interaction of an audio, declared and shown as `placement` asks,
 * of `maxPlays`, its parts, and the plays it reports, in order.
 */
async function placeMedia(
  maxPlays: number,
  {
    seconds = 0.1,
    autostart = false,
    attributes = "",
    audio = "",
    shown,
  }: MediaPlacement = {},
) {
  const placed = await placeInteraction(
    itemMarkup(
      `<qti-media-interaction response-identifier="RESPONSE" autostart="${String(autostart)}" max-plays="${String(maxPlays)}" ${attributes}><qti-prompt>Listen.</qti-prompt><audio src="/tone.wav" ${audio}/></qti-media-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
    shown,
  );
  const media = placed.component.querySelector("audio");
  const control =
    placed.component.shadowRoot?.querySelector<HTMLElement>("[data-play]");
  if (!media || !control) {
    throw new Error("the interaction shows no audio or no control");
  }
  // The audio's file is not served; a file of silence stands in.
  media.src = silence(seconds);
  const played: number[] = [];
  const identifiers: string[] = [];
  placed.item.addEventListener(MediaPlayedEvent.type, (event) => {
    identifiers.push(event.identifier);
    played.push(event.plays);
  });
  return { ...placed, media, control, played, identifiers };
}

/**
 * Resolves once `media` dispatches the event `type`; rejects when it has
 * not within the wait of `@provatia/kernel-testing/waits`.
 */
function mediaEvent(media: HTMLMediaElement, type: string): Promise<void> {
  return eventWithinWait(`the media's ${type}`, (occurred) => {
    const listener = () => occurred(undefined);
    media.addEventListener(type, listener, { once: true });
    return () => media.removeEventListener(type, listener);
  });
}

/**
 * Waits until `media` has played a quarter of a second from where it stands:
 * WebKit plays nothing more of media that is paused as soon as it plays, and
 * then played again.
 */
async function playOn(media: HTMLMediaElement): Promise<void> {
  const from = media.currentTime;
  await expect.poll(() => media.currentTime).toBeGreaterThan(from + 0.25);
}

/** Activates `control` and waits for the play it starts to end. */
async function playThrough(control: HTMLElement, media: HTMLMediaElement) {
  const ended = mediaEvent(media, "ended");
  await userEvent.click(control);
  await ended;
}

/**
 * player/rendering#Media with a play limit
 */
test("once the media has played to its end max-plays times, the control offers no further play and the response is the plays counted", async () => {
  const { component, media, control, reported, played, identifiers } =
    await placeMedia(2);
  expect(media.controls).toBe(false);
  await playThrough(control, media);
  expect(component.response).toEqual({ base: { integer: 1 } });
  await playThrough(control, media);
  expect(component.response).toEqual({ base: { integer: 2 } });
  await component.updateComplete;
  expect(control.getAttribute("aria-disabled")).toBe("true");
  control.click();
  expect(media.paused).toBe(true);
  // A play started by script is paused at its play event. Whether the
  // promise play() returns rejects depends on the media's readyState when
  // play() runs: from HAVE_FUTURE_DATA on, play() queues its resolution
  // before the pause can reject it (HTML, "internal play steps").
  await Promise.allSettled([media.play()]);
  await expect.poll(() => media.paused).toBe(true);
  expect(component.response).toEqual({ base: { integer: 2 } });
  // Each play is reported as a play, which the kernel counts, and never
  // as a response.
  expect(played).toEqual([1, 2]);
  expect(identifiers).toEqual(["RESPONSE", "RESPONSE"]);
  expect(reported.size).toBe(0);
});

test("the control pauses the media while it plays, and shows the plays counted", async () => {
  const { component, media, control } = await placeMedia(0, { seconds: 2 });
  expect(control.textContent.trim()).toBe("Play");
  await userEvent.click(control);
  await component.updateComplete;
  expect(media.paused).toBe(false);
  expect(control.textContent.trim()).toBe("Pause");
  await userEvent.click(control);
  expect(media.paused).toBe(true);
  await playThrough(control, media);
  await component.updateComplete;
  expect(
    component.shadowRoot
      ?.querySelector(".controls span")
      ?.textContent.replace(/\s+/g, " ")
      .trim(),
  ).toBe("Plays 1");
});

test("a play counts before it ends, and a play paused goes on from where it stopped without counting again", async () => {
  const { component, media, control, played } = await placeMedia(1, {
    seconds: 5,
  });
  await userEvent.click(control);
  await expect.poll(() => played).toEqual([1]);
  expect(component.response).toEqual({ base: { integer: 1 } });
  await userEvent.click(control);
  expect(media.paused).toBe(true);
  await component.updateComplete;
  // The play counted goes on, though no further play may start.
  expect(control.hasAttribute("aria-disabled")).toBe(false);
  const resumed = mediaEvent(media, "playing");
  await userEvent.click(control);
  await resumed;
  expect(media.paused).toBe(false);
  expect(played).toEqual([1]);
});

/** player/accessibility#Size chosen while a recording plays */
test("the only play goes on as the candidate chooses a size, and as they turn on another support after it", async () => {
  const offered = {
    active: [],
    offered: ["text-appearance", "line-reader"],
    prohibited: [],
  };
  const given = initialSupports(
    offered,
    pnpDocument("<text-appearance/><line-reader/>"),
  );
  const { item, media, control, played } = await placeMedia(1, {
    seconds: 30,
    shown: { supports: given },
  });
  await userEvent.click(control);
  await expect.poll(() => played).toEqual([1]);
  const offer = new DisplayOffer(offered, given.document);
  for (const names of [[], ["line-reader"]]) {
    item.supports = offer.apply(new Set(names), { ...offer.given, size: 1.5 });
    await item.updateComplete;
    expect(getComputedStyle(item).fontSize).toBe("24px");
    const reached = media.currentTime;
    await expect.poll(() => media.currentTime).toBeGreaterThan(reached);
    expect(media.isConnected).toBe(true);
  }
  expect(played).toEqual([1]);
});

test("a play counted from the host's response stands, and a play beyond max-plays does not start", async () => {
  const { component, media, control, played } = await placeMedia(2);
  component.response = { base: { integer: 2 } };
  await component.updateComplete;
  expect(control.getAttribute("aria-disabled")).toBe("true");
  await media.play().catch(() => undefined);
  await component.updateComplete;
  expect(media.paused).toBe(true);
  expect(played).toEqual([]);
});

test("a play that begins only once the attempt is suspended is stopped, and counts nothing", async () => {
  const { component, media, played } = await placeMedia(1, { seconds: 5 });
  await media.play();
  await expect.poll(() => played).toEqual([1]);
  const other = await placeMedia(1);
  const stopped = vi.spyOn(other.media, "pause");
  other.component.readOnly = true;
  // The media was asked for before, and has loaded since.
  other.media.dispatchEvent(new Event("playing"));
  expect(stopped).toHaveBeenCalledOnce();
  expect(other.played).toEqual([]);
  // One already begun goes on.
  const kept = vi.spyOn(media, "pause");
  component.readOnly = true;
  media.dispatchEvent(new Event("playing"));
  expect(kept).not.toHaveBeenCalled();
});

test("read-only, the controls start no play by the pointer, touch, or the keyboard, and are marked aria-disabled, and a play started otherwise is paused uncounted", async () => {
  const responses = { RESPONSE: { base: { integer: 1 } } };
  const { component, media, control, played } = await placeMedia(3, {
    seconds: 2,
    attributes: 'data-qti-media-player-controls="play rewind"',
    shown: { responses, readOnly: true },
  });
  const rewind = partOf(component, "[data-rewind]", "control that rewinds");
  for (const modality of MODALITIES) {
    await activate(control, modality);
    await activate(rewind, modality);
  }
  expect(media.paused).toBe(true);
  expect([
    control.getAttribute("aria-disabled"),
    rewind.getAttribute("aria-disabled"),
  ]).toEqual(["true", "true"]);
  const paused = mediaEvent(media, "pause");
  await media.play().catch(() => undefined);
  await paused;
  expect(played).toEqual([]);
  expect(component.response).toEqual(responses.RESPONSE);
});

test("a loop given as the boolean 1 plays the media again on its own while plays remain", async () => {
  const { media, control, played } = await placeMedia(2, {
    attributes: 'loop="1"',
  });
  await userEvent.click(control);
  // The media reads ended before the component's listener of the event
  // has run, so the poll waits for what that listener changes.
  await expect.poll(() => control.getAttribute("aria-disabled")).toBe("true");
  expect(played).toEqual([1, 2]);
  expect(media.ended).toBe(true);
});

/**
 * player/rendering#Loop of the media element
 */
test("a loop the media element declares plays the media no more often than max-plays", async () => {
  const { component, media, control, played } = await placeMedia(1, {
    audio: 'loop="true"',
  });
  expect(media.loop).toBe(false);
  // A media element that loops never ends a play.
  await playThrough(control, media);
  expect(played).toEqual([1]);
  await component.updateComplete;
  expect(control.getAttribute("aria-disabled")).toBe("true");
});

/**
 * player/rendering#Video with captions
 * player/rendering#Two caption tracks in one language
 */
test("a video's caption tracks are offered in a list, named by their labels, or else by their languages or, without a well-formed language tag, by their place, from which the candidate shows one", async () => {
  const { component } = await placeInteraction(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" autostart="false"><qti-prompt>Watch.</qti-prompt><video width="320" height="180"><track kind="captions" src="/en.vtt" srclang="en"/><track kind="subtitles" src="/id.vtt" srclang="id"/><track kind="captions" src="/us.vtt" srclang="en_US"/><track kind="captions" src="/simplified.vtt" srclang="en" label="English, simplified"/></video></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  const video = component.querySelector("video");
  const list = component.shadowRoot?.querySelector("select");
  if (!video || !list) {
    throw new Error("the interaction shows no video or no list of captions");
  }
  expect(video.controls).toBe(false);
  expect(list.labels[0]?.textContent.trim()).toBe("Captions");
  expect([...list.options].map((option) => option.text.trim())).toEqual([
    "Off",
    "English",
    "Indonesian",
    "Captions 3",
    "English, simplified",
  ]);
  const shown = () =>
    [...video.textTracks]
      .filter((track) => track.mode === "showing")
      .map((track) => track.label);
  await userEvent.selectOptions(list, "English, simplified");
  expect(shown()).toEqual(["English, simplified"]);
  await userEvent.selectOptions(list, "Off");
  expect(shown()).toEqual([]);
});

test("the description toggle shows the description of the video's current time in a polite live region, until it is turned off", async () => {
  const { item, component } = await placeInteraction(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" autostart="false"><qti-prompt>Watch.</qti-prompt><video width="320" height="180"><track kind="descriptions" src="/en.vtt" srclang="en"/></video></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  const video = component.querySelector("video");
  const toggle =
    component.shadowRoot?.querySelector<HTMLElement>("[data-describe]");
  const region = component.shadowRoot?.querySelector(".description");
  const [track] = video?.textTracks ?? [];
  if (!video || !toggle || !region || !track) {
    throw new Error("the interaction shows no description toggle or region");
  }
  // The video's files are not served; silence and a description stand in.
  video.src = silence(60);
  video.querySelector("track")?.setAttribute(
    "src",
    URL.createObjectURL(
      new Blob(["WEBVTT\n\n00:00.300 --> 01:00.000\nMars rises.\n"], {
        type: "text/vtt",
      }),
    ),
  );
  expect(region.getAttribute("aria-live")).toBe("polite");
  expect(toggle.getAttribute("aria-pressed")).toBe("false");
  await userEvent.click(toggle);
  expect(toggle.getAttribute("aria-pressed")).toBe("true");
  expect(track.mode).toBe("hidden");
  await userEvent.click(partOf(component, "[data-play]", "control that plays"));
  await expect.poll(() => region.textContent.trim()).toBe("Mars rises.");
  item.dir = "rtl";
  expect(directionOf(item, "Mars rises.")).toBe("ltr");
  await userEvent.click(toggle);
  expect(toggle.getAttribute("aria-pressed")).toBe("false");
  expect(track.mode).toBe("disabled");
  await component.updateComplete;
  expect(region.textContent.trim()).toBe("");
});

test("the controls attribute of the shared vocabulary names the controls offered, and none offers none", async () => {
  const { component } = await placeInteraction(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" data-qti-media-player-controls="none"><audio src="/tone.wav"/></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  expect(
    component.shadowRoot?.querySelectorAll(
      "[data-play], [data-rewind], [data-describe], select",
    ),
  ).toHaveLength(0);
  const offered = await placeInteraction(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" data-qti-media-player-controls="play rewind"><audio src="/tone.wav"/></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  expect(
    [
      ...(offered.component.shadowRoot?.querySelectorAll<HTMLElement>(
        "[data-play], [data-rewind], [data-describe], select",
      ) ?? []),
    ].map((control) => Object.keys(control.dataset)),
  ).toEqual([["play"], ["rewind"]]);
});

test("the control that rewinds returns the media to its start, which begins another play", async () => {
  const { component, control, played } = await placeMedia(2, {
    seconds: 2,
    attributes: 'data-qti-media-player-controls="play rewind"',
  });
  const rewind =
    component.shadowRoot?.querySelector<HTMLElement>("[data-rewind]");
  await userEvent.click(control);
  await expect.poll(() => played).toEqual([1]);
  await userEvent.click(rewind ?? document.body);
  await expect.poll(() => played).toEqual([1, 2]);
  await component.updateComplete;
  expect(rewind?.getAttribute("aria-disabled")).toBe("true");
});

/** player/rendering#Recording taken back by the phone's own controls */
test("a recording whose plays are limited goes on from its place where the browser's own controls move it, and any other from where they do", async () => {
  for (const [maxPlays, isKept] of [
    [1, true],
    [0, false],
  ] as const) {
    const { item, media, control, played } = await placeMedia(maxPlays, {
      seconds: 4,
    });
    await userEvent.click(control);
    await expect.poll(() => media.currentTime).toBeGreaterThan(1.2);
    for (const place of [0, 3.9]) {
      const reached = media.currentTime;
      const moved = mediaEvent(media, "seeked");
      media.currentTime = place;
      await moved;
      await expect.poll(() => media.seeking).toBe(false);
      expect(Math.abs(media.currentTime - reached) < 1).toBe(isKept);
    }
    expect(played).toEqual([1]);
    item.remove();
  }
});

/**
 * player/accessibility#Media played by a double click
 * player/accessibility#Media begun anew by a double click
 */
test("a double click on the control that plays the media does not pause it, and one on the control that rewinds it begins one play", async () => {
  const { component, control, media, played } = await placeMedia(3, {
    seconds: 5,
    attributes: 'data-qti-media-player-controls="play rewind"',
  });
  const rewind = partOf(component, "[data-rewind]", "control that rewinds");
  for (const [pressed, plays] of [
    [control, [1]],
    [rewind, [1, 2]],
  ] as const) {
    // As a hand does, so that the media plays before the second click.
    await userEvent.dblClick(pressed, { delay: 100 });
    await expect.poll(() => played).toEqual(plays);
    expect(media.paused).toBe(false);
    expect(media.currentTime).toBeLessThan(2);
  }
});

test("a play is paused no more often than the pause count allows, and a pause ends after the pause duration, each play counted apart", async () => {
  const { component, control, media } = await placeMedia(0, {
    seconds: 1,
    attributes:
      'data-qti-media-player-pause-count="1" data-qti-media-player-pause-duration="0.2"',
  });
  await userEvent.click(control);
  await playOn(media);
  const resumed = mediaEvent(media, "playing");
  // Within the page, so that the check does not outlast the pause.
  control.click();
  expect(media.paused).toBe(true);
  await resumed;
  await component.updateComplete;
  expect(control.getAttribute("aria-disabled")).toBe("true");
  // The count is that of one play: the next may be paused again.
  await mediaEvent(media, "ended");
  const next = mediaEvent(media, "playing");
  await userEvent.click(control);
  await next;
  await component.updateComplete;
  expect(control.hasAttribute("aria-disabled")).toBe(false);
});

test("a play the candidate starts begins after the pause delay", async () => {
  const { component, control, media } = await placeMedia(0, {
    seconds: 2,
    attributes: 'data-qti-media-player-pause-delay="0.2"',
  });
  const started = mediaEvent(media, "playing");
  // Within the page, so that the checks do not outlast the delay.
  control.click();
  await component.updateComplete;
  expect(media.paused).toBe(true);
  expect(control.getAttribute("aria-disabled")).toBe("true");
  await started;
  expect(media.paused).toBe(false);
});

/** Takes `item` out of the page as it plays `media`, as a break does. */
async function takeOut(item: HTMLElement, media: HTMLMediaElement) {
  await playOn(media);
  const paused = mediaEvent(media, "pause");
  item.remove();
  await paused;
  return media.currentTime;
}

/** player/rendering#Recording played once */
test("media that played as a break took it from the page stands where it was, and its control goes on from there without counting again", async () => {
  const { item, component, media, control, played } = await placeMedia(1, {
    seconds: 5,
  });
  await userEvent.click(control);
  await expect.poll(() => played).toEqual([1]);
  const reached = await takeOut(item, media);
  document.body.append(item);
  await component.updateComplete;
  expect(media.paused).toBe(true);
  expect(media.currentTime).toBe(reached);
  expect(control.textContent.trim()).toBe("Play");
  await userEvent.click(control);
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached);
  expect(component.response).toEqual({ base: { integer: 1 } });
  expect(played).toEqual([1]);
});

/**
 * A media interaction whose one play the candidate starts and no control
 * pauses, its audio, and the control that starts it.
 */
async function placeUnpausable() {
  const { item, component } = await placeInteraction(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" autostart="true" max-plays="1" data-qti-media-player-controls="none"><audio src="/tone.wav"/></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  const media = component.querySelector("audio");
  if (!media) {
    throw new Error("the interaction shows no audio");
  }
  media.src = silence(5);
  const start = partOf(component, "[data-play]", "control that starts it");
  return { item, component, media, start };
}

/** The names and states that `control` has in turn from now on. */
function changesOf(control: HTMLElement, media: HTMLMediaElement) {
  const changes: string[] = [];
  const observer = new MutationObserver(() => {
    const name = control.textContent.trim();
    const state = control.hasAttribute("aria-disabled") ? "unavailable" : "";
    changes.push([name, state, media.ended ? "at the end" : ""].join(" "));
  });
  observer.observe(control, {
    attributeFilter: ["aria-disabled"],
    characterData: true,
    childList: true,
    subtree: true,
  });
  onTestFinished(() => observer.disconnect());
  return changes;
}

/** player/rendering#Focus on the control of media without a pause */
test("the control of media that offers no pause becomes unavailable under the focus only as the last play of a loop ends, and a press meanwhile does nothing", async () => {
  const { media, control, played } = await placeMedia(2, {
    seconds: 1,
    autostart: true,
    attributes:
      'loop="true" data-qti-media-player-controls="none" data-qti-media-player-pause-delay="0.2"',
  });
  const changes = changesOf(control, media);
  const paused = vi.spyOn(media, "pause");
  // Without the focus, as Safari on a Mac and assistive technology press it.
  control.click();
  await expect.poll(() => played).toEqual([1]);
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => played).toEqual([1, 2]);
  await expect.poll(() => changes).toEqual(["Play unavailable at the end"]);
  expect(paused).not.toHaveBeenCalled();
});

/** player/rendering#Focus on the control of media without a pause */
test("the control of media that offers no pause becomes unavailable as the focus leaves it", async () => {
  const { media, control } = await placeMedia(1, {
    seconds: 5,
    autostart: true,
    attributes: 'data-qti-media-player-controls="none"',
  });
  await userEvent.click(control);
  await playOn(media);
  expect(control.hasAttribute("aria-disabled")).toBe(false);
  await userEvent.keyboard("{Tab}");
  await expect.poll(() => control.getAttribute("aria-disabled")).toBe("true");
  expect(media.paused).toBe(false);
});

/** player/rendering#Loop of media that may be paused */
test("the control that pauses the media keeps its name between two plays of a loop", async () => {
  const { media, control, played } = await placeMedia(2, {
    attributes: 'loop="true"',
  });
  const changes = changesOf(control, media);
  await userEvent.click(control);
  await expect
    .poll(() => changes)
    .toEqual(["Pause  ", "Play unavailable at the end"]);
  expect(played).toEqual([1, 2]);
});

/** player/rendering#Play that the device pauses */
test("media that the device pauses, where no control does, goes on by the control that started it, without counting again", async () => {
  const { component, media, start } = await placeUnpausable();
  await userEvent.click(start);
  await expect.poll(() => media.currentTime).toBeGreaterThan(0.2);
  const paused = mediaEvent(media, "pause");
  media.pause();
  await paused;
  await component.updateComplete;
  const reached = media.currentTime;
  expect(start.getAttribute("aria-disabled")).toBeNull();
  await userEvent.click(start);
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached);
  await expect.poll(() => component.response).toEqual({ base: { integer: 1 } });
});

test("media without a control that pauses it goes on by itself after a break, or where the browser refuses, by the control that started it", async () => {
  const { item, component, media, start } = await placeUnpausable();
  await userEvent.click(start);
  const reached = await takeOut(item, media);
  document.body.append(item);
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached);
  expect(start.getAttribute("aria-disabled")).toBe("true");

  const again = await takeOut(item, media);
  const play = vi
    .spyOn(HTMLMediaElement.prototype, "play")
    .mockRejectedValue(new DOMException("", "NotAllowedError"));
  document.body.append(item);
  await expect.poll(() => play.mock.calls.length).toBe(1);
  play.mockRestore();
  await component.updateComplete;
  expect(media.paused).toBe(true);
  expect(start.getAttribute("aria-disabled")).toBeNull();
  await userEvent.click(start);
  await expect.poll(() => media.currentTime).toBeGreaterThan(again);
  await expect.poll(() => component.response).toEqual({ base: { integer: 1 } });
});

/**
 * player/rendering#Autoplay of the media element
 */
test("an autoplay the media element declares starts no play where no pause control is offered", async () => {
  const { component, reported } = await placeInteraction(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" data-qti-media-player-controls="none"><audio src="/tone.wav" autoplay="true" muted="true"/></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  const media = component.querySelector("audio");
  if (!media) {
    throw new Error("the interaction shows no audio");
  }
  expect(media.autoplay).toBe(false);
  // The audio's file is not served; a file of silence stands in, muted, as
  // a browser lets muted media play on its own.
  const ready = mediaEvent(media, "canplaythrough");
  media.src = silence(0.1);
  await ready;
  expect(media.paused).toBe(true);
  expect(component.response).toBeUndefined();
  expect(reported).toEqual(new Map());
});

/**
 * player/rendering#Autostart with a pause control
 * player/rendering#Autostart without a pause control
 */
test.each([
  ["", true],
  ['data-qti-media-player-controls="rewind"', false],
  ['data-qti-media-player-controls="none"', false],
])(
  "autostart starts the media on its own only where a pause control is offered (%j, %s)",
  async (attributes, starts) => {
    const play = vi.spyOn(HTMLMediaElement.prototype, "play");
    try {
      await placeInteraction(
        itemMarkup(
          `<qti-media-interaction response-identifier="RESPONSE" autostart="true" ${attributes}><audio src="/tone.wav"/></qti-media-interaction>`,
          '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
        ),
        "provatia-media-interaction",
      );
      expect(play).toHaveBeenCalledTimes(starts ? 1 : 0);
    } finally {
      play.mockRestore();
    }
  },
);

/** player/rendering#Media loaded anew */
test("media loaded anew while it plays stops, and the control plays it again", async () => {
  const { media, control } = await placeMedia(0, { seconds: 5 });
  const playing = mediaEvent(media, "playing");
  await userEvent.click(control);
  await playing;
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.media.pause);
  media.load();
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.media.play);
  const again = mediaEvent(media, "playing");
  await userEvent.click(control);
  await again;
});

/** player/rendering#Media that does not load */
test.each(["src", "source"] as const)(
  "media that does not load, its file named by its %s, counts no play, and says so until it plays",
  async (named) => {
    const { component, media, control, played } = await placeMedia(1);
    const message = () =>
      component.shadowRoot?.querySelector('[role="alert"]')?.textContent.trim();
    const name = (href: string) => {
      if (named === "src") {
        media.src = href;
        return;
      }
      const source = document.createElement("source");
      source.src = href;
      media.removeAttribute("src");
      media.replaceChildren(source);
      media.load();
    };
    name(new URL("/test/images/missing.wav", location.origin).href);
    await userEvent.click(control);
    await expect.poll(message).toBe(ENGLISH.strings.media.unloaded);
    await component.updateComplete;
    expect(control.textContent.trim()).toBe(ENGLISH.strings.media.play);
    expect(played).toEqual([]);
    name(silence(0.1));
    const ended = mediaEvent(media, "ended");
    await userEvent.click(control);
    await ended;
    await component.updateComplete;
    expect(message()).toBeUndefined();
    expect(played).toEqual([1]);
  },
);
