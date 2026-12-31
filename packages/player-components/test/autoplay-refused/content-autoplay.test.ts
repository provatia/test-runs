/**
 * A recording of content that starts by itself, in a browser that refuses
 * to start media no person started, in a file of its own, as a press in a
 * page lets it start media from then on.
 */
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../samples/items.ts";
import { ENGLISH } from "../../src/locales/index.ts";
import { placeItem } from "../placed-item.ts";
import { silence } from "../silence.ts";

/**
 * player/rendering#Recording that starts by itself, refused
 * player/rendering#Focus as a recording plays on
 * player/rendering#Recording that plays once
 * player/rendering#Recording with controls
 */
test("a stimulus's recording that starts by itself without controls says that it waits for the control that starts it, plays once, and offers nothing that plays it again; one with controls keeps them", async () => {
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.stimuli = [
    {
      identifier: "listening-1",
      markup: `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="listening-1" title="Listening" xml:lang="en"><qti-stimulus-body><audio id="once" src="/once.wav" autoplay="true"/><audio id="again" src="/again.wav" controls="controls"/></qti-stimulus-body></qti-assessment-stimulus>`,
    },
  ];
  await item.updateComplete;
  const root = item.shadowRoot?.querySelector('[part="stimulus"]')?.shadowRoot;
  const once = root?.querySelector<HTMLAudioElement>("#once");
  const again = root?.querySelector<HTMLAudioElement>("#again");
  const start = root?.querySelector("provatia-media-start");
  if (!root || !once || !again || !start) {
    throw new Error("the stimulus shows no recordings, or no start control");
  }
  once.src = silence(1);
  await customElements.whenDefined("provatia-media-start");
  const control = await expect
    .poll(() => start.shadowRoot?.querySelector("button"), {
      timeout: MAX_WAIT_MILLISECONDS,
    })
    .toBeTruthy()
    .then(() => start.shadowRoot?.querySelector("button"));
  expect(once.paused).toBe(true);
  expect(control?.textContent.trim()).toBe(ENGLISH.strings.media.play);
  const told = () =>
    start.shadowRoot?.querySelector('[role="alert"]')?.textContent.trim();
  await expect.poll(told).toBe(ENGLISH.strings.media.refused);
  control?.focus();
  await userEvent.keyboard("{Enter}");
  // A break takes it from the page while it plays, and it goes on after.
  await expect.poll(() => once.currentTime).toBeGreaterThan(0.1);
  await start.updateComplete;
  expect(told()).toBeUndefined();
  expect(root.activeElement).toBe(start);
  expect(start.shadowRoot?.activeElement).toBe(control);
  item.remove();
  await expect.poll(() => once.paused).toBe(true);
  const reached = once.currentTime;
  expect(reached).toBeLessThan(1);
  document.body.append(item);
  expect(once.currentTime).toBe(reached);
  await expect
    .poll(() => once.ended, { timeout: MAX_WAIT_MILLISECONDS })
    .toBe(true);
  await start.updateComplete;
  expect(start.shadowRoot?.querySelector("button")).toBeNull();
  expect([once.controls, again.controls]).toEqual([false, true]);
  expect(root.querySelectorAll("provatia-volume-control")).toHaveLength(2);
});
