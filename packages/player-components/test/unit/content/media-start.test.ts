import { nextEvent } from "@provatia/browser-testing/events";
import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { bodyRoot, placeItem, renderBody } from "../../placed-item.ts";
import { silence } from "../../silence.ts";

/** player/rendering#Recording that starts by itself, not loaded */
test("a stimulus's recording that starts by itself and does not load has a control, which loads and plays it", async () => {
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  await item.updateComplete;
  // Pressed in, the page may start media by itself.
  await userEvent.click(item);
  item.stimuli = [
    {
      identifier: "listening-1",
      markup:
        '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="listening-1" title="Listening" xml:lang="en"><qti-stimulus-body><audio src="/test/images/missing.wav" autoplay="true"/></qti-stimulus-body></qti-assessment-stimulus>',
    },
  ];
  await item.updateComplete;
  const root = item.shadowRoot?.querySelector('[part="stimulus"]')?.shadowRoot;
  const recording = root?.querySelector("audio");
  const control = () =>
    root
      ?.querySelector("provatia-media-start")
      ?.shadowRoot?.querySelector("button");
  await expect
    .poll(() => control()?.textContent.trim())
    .toBe(ENGLISH.strings.media.play);
  if (!recording) {
    throw new Error("the stimulus shows no recording");
  }

  // The file can be reached now: a source is not looked at until the media
  // is loaded again.
  const source = document.createElement("source");
  source.src = silence(0.1);
  recording.removeAttribute("src");
  recording.append(source);
  await userEvent.click(control() as Element);
  await expect.poll(() => recording.ended).toBe(true);
  await expect.poll(control).toBeNull();
  expect(root?.activeElement?.localName).toBe("provatia-volume-control");
});

/**
 * player/rendering#Recording that the device stops
 * player/rendering#Focus as a recording plays on
 */
test("a recording that the device stops before its end has the control that plays it on, which keeps the focus until the end", async () => {
  const { item, body } = await renderBody(
    itemMarkup('<audio src="/orbit.wav" autoplay="true"/>'),
  );
  // Pressed in, the page may start media by itself.
  await userEvent.click(item);
  const recording = body.querySelector("audio");
  const control = () =>
    body
      .querySelector("provatia-media-start")
      ?.shadowRoot?.querySelector("button");
  if (!recording) {
    throw new Error("the item shows no recording");
  }
  recording.src = silence(1);
  await expect.poll(() => recording.currentTime).toBeGreaterThan(0.4);
  expect(control()).toBeNull();

  recording.pause();

  await expect
    .poll(() => control()?.textContent.trim())
    .toBe(ENGLISH.strings.media.play);
  const reached = recording.currentTime;
  const pressed = control();
  const playing = nextEvent(recording, "playing");
  // Without the focus, as Safari on a Mac and assistive technology press it.
  pressed?.click();
  await playing;
  // WebKit goes on from what has been heard, a tenth of a second behind.
  expect(recording.currentTime).toBeGreaterThan(reached - 0.2);
  await expect.poll(() => recording.currentTime).toBeGreaterThan(reached);
  expect(focusedElement()).toBe(pressed);
  await expect.poll(() => recording.ended).toBe(true);
  await expect.poll(control).toBeNull();
  expect(bodyRoot(item).activeElement?.localName).toBe(
    "provatia-volume-control",
  );
});

/** player/rendering#Recording taken back by the phone's own controls */
test("a recording that plays once is heard no second time, wherever the browser's own controls move it and once it has ended", async () => {
  const { item, body } = await renderBody(
    itemMarkup('<audio src="/orbit.wav" autoplay="true"/>'),
  );
  // Pressed in, the page may start media by itself.
  await userEvent.click(item);
  const recording = body.querySelector("audio");
  if (!recording) {
    throw new Error("the item shows no recording");
  }
  recording.src = silence(5);
  await expect.poll(() => recording.currentTime).toBeGreaterThan(4);
  const started = performance.now();
  recording.currentTime = 0;
  await expect.poll(() => recording.ended).toBe(true);
  expect(performance.now() - started).toBeLessThan(4_900);

  await recording.play().catch(() => undefined);
  await expect.poll(() => recording.ended).toBe(true);
  expect(recording.currentTime).toBeGreaterThan(4.5);
});

/** player/rendering#Recording whose connection is lost */
test("a recording whose connection is lost plays on from where it stood, by the address renewed meanwhile", async () => {
  const markup = (grant: string) =>
    itemMarkup(
      `<audio autoplay="true"><source src="/v1/assets/${grant}/root/orbit.wav"/></audio>`,
    );
  const { item, body } = await renderBody(markup("grant-1"));
  // Pressed in, the page may start media by itself.
  await userEvent.click(item);
  const recording = body.querySelector("audio");
  if (!recording) {
    throw new Error("the item shows no recording");
  }
  const start = async () => {
    const control = () =>
      body
        .querySelector("provatia-media-start")
        ?.shadowRoot?.querySelector("button");
    await expect.poll(control).not.toBeNull();
    const playing = nextEvent(recording, "playing");
    await userEvent.click(control() as Element);
    await playing;
  };
  // The file is not served; silence stands in for it, and this for what a
  // browser says of one that stops coming, until it is loaded again.
  recording.src = silence(4);
  let error: Partial<MediaError> | null = null;
  vi.spyOn(recording, "error", "get").mockImplementation(
    () => error as MediaError | null,
  );
  recording.addEventListener("emptied", () => (error = null));
  const loseConnection = () => {
    recording.playbackRate = 0;
    error = {};
    recording.dispatchEvent(new Event("error"));
  };
  await expect.poll(() => recording.currentTime).toBeGreaterThan(1);

  loseConnection();
  await start();
  expect(recording.currentTime).toBeGreaterThan(0.8);

  loseConnection();
  item.markup = markup("grant-2");
  await expect
    .poll(() => recording.querySelector("source")?.src)
    .toBe("https://kernel.example/v1/assets/grant-2/root/orbit.wav");
  await start();
  expect(recording.currentTime).toBeGreaterThan(0.8);
});

/**
 * player/rendering#Recording that plays once
 * player/rendering#Return to a question with a recording of its own
 */
test("a question's own recording that starts by itself without controls plays once each time it is shown, though content has it loop", async () => {
  const { item, body } = await renderBody(
    itemMarkup('<audio src="/orbit.wav" autoplay="true" loop="true"/>'),
  );
  // Pressed in, the page may start media by itself.
  await userEvent.click(item);
  const recording = body.querySelector("audio");
  if (!recording) {
    throw new Error("the item shows no recording");
  }
  recording.src = silence(0.1);
  await expect.poll(() => recording.ended).toBe(true);

  const { markup } = item;
  item.markup = itemMarkup("<p>Question 2</p>");
  await item.updateComplete;
  item.markup = markup;
  await item.updateComplete;
  const again = bodyRoot(item).querySelector("audio");
  expect([again?.autoplay, again?.ended]).toEqual([true, false]);
});

/**
 * player/rendering#Recording played on by the keyboard on a phone
 * player/rendering#Focus as a recording plays on
 */
test("the focus keeps its place as the control leaves at the end where only the device sets the volume", async () => {
  // Stands in for WebKit on an iPhone, which says so of its media.
  vi.spyOn(CSS, "supports").mockReturnValue(true);
  vi.spyOn(HTMLMediaElement.prototype, "matches").mockReturnValue(true);
  const { item, body } = await renderBody(
    itemMarkup(
      '<p><qti-text-entry-interaction response-identifier="BEFORE"/></p><audio src="/orbit.wav" autoplay="true"/><p><qti-text-entry-interaction response-identifier="AFTER"/></p>',
      '<qti-response-declaration identifier="BEFORE" cardinality="single" base-type="string"/><qti-response-declaration identifier="AFTER" cardinality="single" base-type="string"/>',
    ),
  );
  const control = () =>
    body
      .querySelector("provatia-media-start")
      ?.shadowRoot?.querySelector("button");
  await expect.poll(control).not.toBeNull();
  body.querySelector("audio")?.setAttribute("src", silence(1));
  await item.updateComplete;
  control()?.focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(control).toBeNull();

  await userEvent.keyboard("{Tab}");
  expect(
    bodyRoot(item).activeElement?.getAttribute("data-response-identifier"),
  ).toBe("AFTER");
});
