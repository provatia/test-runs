import { expect, onTestFinished, test, vi } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { placeItem } from "../../placed-item.ts";
import { recordSpeech } from "../../recorded-speech.ts";
import { turnedOn } from "../../supports.ts";

/** player/accessibility#Voices of the device listed later */
test("the first press waits until the voices of the device are listed, for which the browser was asked before", async () => {
  const spoken = recordSpeech([]);
  const listing = vi.spyOn(speechSynthesis, "getVoices");
  /** Has the browser list `voices` from now on. */
  const list = (voices: readonly Partial<SpeechSynthesisVoice>[]) => {
    listing.mockReturnValue([...voices] as SpeechSynthesisVoice[]);
    speechSynthesis.dispatchEvent(new Event("voiceschanged"));
  };
  const item = placeItem(
    itemMarkup('<p xml:lang="id">Planet mana yang merah?</p>'),
  );
  expect(listing).not.toHaveBeenCalled();
  item.supports = turnedOn(
    ["spoken"],
    "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>",
  );
  await item.updateComplete;
  const part = (name: string) =>
    item.shadowRoot?.querySelector<HTMLElement>(`[part="${name}"]`);
  await expect.poll(() => part("read-aloud")).not.toBeNull();
  expect(listing).toHaveBeenCalledOnce();

  const waiting = vi.spyOn(speechSynthesis, "addEventListener");
  onTestFinished(() => {
    waiting.mockRestore();
  });
  part("read-aloud")?.click();
  await expect.poll(() => waiting.mock.calls.length).toBe(1);
  const remote = { lang: "id-ID", localService: false };
  list([remote]);
  await new Promise((passed) => {
    setTimeout(passed, 100);
  });
  expect(spoken).toEqual([]);
  const own = { lang: "id_ID", localService: true };
  list([remote, own]);
  await expect.poll(() => spoken.length).toBe(1);
  expect(spoken[0]).toMatchObject({
    text: "Planet mana yang merah?",
    voice: own,
  });
  expect(part("voiceless")?.textContent.trim()).toBe("");
});
