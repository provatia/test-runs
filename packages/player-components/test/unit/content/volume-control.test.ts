import { scrollFrom } from "@provatia/player-testing/modalities";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { forgetVolume, lastVolume } from "../../../src/content/last-volume.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { bodyRoot, placeInteraction, placeItem } from "../../placed-item.ts";

/** An item of a media interaction that plays a recording. */
const RECORDING = itemMarkup(
  '<qti-media-interaction response-identifier="RESPONSE" max-plays="0"><qti-prompt>Listen.</qti-prompt><audio src="/tone.wav"/></qti-media-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
);

afterEach(() => {
  vi.restoreAllMocks();
});

/** The range of `control`, a volume control. */
function rangeOf(control: Element): HTMLInputElement {
  const range = control.shadowRoot?.querySelector("input");
  if (!range) {
    throw new Error("the volume control shows no range");
  }
  return range;
}

/**
 * The media of the recording of a media interaction placed in the page, and
 * the range of its volume, once both are shown.
 */
async function placeRecording() {
  const { component } = await placeInteraction(
    RECORDING,
    "provatia-media-interaction",
  );
  const media = component.querySelector("audio");
  const control = component.querySelector("provatia-volume-control");
  if (media === null || control === null) {
    throw new Error("the interaction shows no audio or no volume");
  }
  // The control's module loads once media is first shown.
  await customElements.whenDefined("provatia-volume-control");
  await control.updateComplete;
  return { component, media, control, range: rangeOf(control) };
}

/** player/rendering#Volume set by the keyboard */
test("five presses of the down arrow key take a recording from 100% to 50%, which the control is read as", async () => {
  const { media, control, range } = await placeRecording();
  range.focus();
  // A test before may have set the volume, which the next media takes.
  await userEvent.keyboard("{End}");
  await control.updateComplete;
  expect([media.volume, range.getAttribute("aria-valuetext")]).toEqual([
    1,
    "100%",
  ]);
  await userEvent.keyboard("{ArrowDown>5/}");
  await control.updateComplete;
  expect(media.volume).toBe(0.5);
  expect(range.getAttribute("aria-valuetext")).toBe("50%");
  expect(await accessibleNodes()).toContainEqual({
    role: "slider",
    name: "Volume",
    description: "",
  });
  // The control stands among those of the interaction.
  expect(control.assignedSlot?.name).toBe("volume");
});

/** player/rendering#Page scrolled past the volume */
test("a finger that scrolls the page from the volume leaves it, and that of the next recording, where it was", async () => {
  const { media, control, range } = await placeRecording();
  range.focus();
  await userEvent.keyboard("{End}{ArrowDown>3/}");
  await scrollFrom(range, 0);
  await control.updateComplete;
  expect([media.volume, range.value, lastVolume()]).toEqual([0.7, "70", 0.7]);
});

/** player/rendering#Volume of the next recording */
test("a recording shown after the volume was set plays at that volume", async () => {
  const first = await placeRecording();
  first.range.focus();
  await userEvent.keyboard("{End}{ArrowDown>5/}");
  first.range.blur();
  const next = await placeRecording();
  expect([next.media.volume, next.range.value]).toEqual([0.5, "50"]);
});

test("a recording shown once the volume set is forgotten plays at the whole volume", async () => {
  const first = await placeRecording();
  first.range.focus();
  await userEvent.keyboard("{Home}");
  first.range.blur();
  expect(first.media.volume).toBe(0);
  forgetVolume();
  const next = await placeRecording();
  expect([next.media.volume, next.range.value]).toEqual([1, "100"]);
});

test("audio in the content has its volume beside the browser's controls, and a volume set there is the next media's", async () => {
  const item = placeItem(
    itemMarkup(
      '<p>Listen.</p><audio src="/tone.wav" controls="controls"/>',
      "",
    ),
  );
  item.locale = INDONESIAN;
  await item.updateComplete;
  const media = bodyRoot(item).querySelector("audio");
  const control = bodyRoot(item).querySelector("provatia-volume-control");
  if (media === null || control === null) {
    throw new Error("the item shows no audio or no volume");
  }
  expect(media.controls).toBe(true);
  expect(media.nextElementSibling).toBe(control);
  await customElements.whenDefined("provatia-volume-control");
  await control.updateComplete;
  expect(control.shadowRoot?.querySelector("label")?.textContent).toBe(
    INDONESIAN.strings.media.volume,
  );
  const changed = new Promise((resolve) => {
    media.addEventListener("volumechange", resolve, { once: true });
  });
  media.volume = 0.3;
  await changed;
  await control.updateComplete;
  expect(rangeOf(control).getAttribute("aria-valuetext")).toBe("30%");
  const next = await placeRecording();
  expect(next.media.volume).toBe(0.3);
});

/** player/rendering#Recording that its content mutes */
test("the volume of a recording that its content mutes is at 0%, and has it heard once it is set", async () => {
  const item = placeItem(
    itemMarkup('<audio src="/tone.wav" controls="controls" muted="muted"/>'),
  );
  await item.updateComplete;
  const media = bodyRoot(item).querySelector("audio");
  const control = bodyRoot(item).querySelector("provatia-volume-control");
  if (media === null || control === null) {
    throw new Error("the item shows no audio or no volume");
  }
  expect(media.muted).toBe(true);
  expect(rangeOf(control).getAttribute("aria-valuetext")).toBe("0%");
  rangeOf(control).focus();
  await userEvent.keyboard("{ArrowUp>3/}");
  await control.updateComplete;
  expect(media.muted).toBe(false);
  expect(media.volume).toBeCloseTo(0.3);
  expect(rangeOf(control).getAttribute("aria-valuetext")).toBe("30%");
});

/**
 * Has the browser answer for the pseudo-class of a locked volume as WebKit
 * does on an iPhone, or, unless `isKnown`, as a browser that lacks it.
 */
function answerForLockedVolume(isKnown: boolean): void {
  vi.spyOn(CSS, "supports").mockImplementation(
    (condition) => isKnown && condition === "selector(:volume-locked)",
  );
  vi.spyOn(HTMLMediaElement.prototype, "matches").mockImplementation(
    (selector) => {
      if (!isKnown) {
        throw new DOMException("not a valid selector", "SyntaxError");
      }
      return selector === ":volume-locked";
    },
  );
}

/** player/rendering#Recording on a phone that sets the volume by its buttons alone */
test("a recording whose volume the browser leaves to the buttons of the device has its Play control and none of its volume", async () => {
  answerForLockedVolume(true);
  const { component, control } = await placeRecording();
  const play = component.shadowRoot?.querySelector("[data-play]");
  expect([play?.checkVisibility(), control.checkVisibility()]).toEqual([
    true,
    false,
  ]);
});

test("a recording has the control of its volume in a browser that does not know of a locked volume", async () => {
  answerForLockedVolume(false);
  const { control } = await placeRecording();
  expect(control.checkVisibility()).toBe(true);
});
