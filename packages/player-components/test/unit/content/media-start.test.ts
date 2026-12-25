import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { placeItem } from "../../placed-item.ts";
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
});
