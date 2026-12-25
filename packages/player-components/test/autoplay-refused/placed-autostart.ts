/** A media interaction with `autostart`, placed as a test of autoplay asks. */

import { itemMarkup } from "../../samples/items.ts";
import { MediaPlayedEvent } from "../../src/index.ts";
import { placeInteraction } from "../placed-item.ts";
import { silence } from "../silence.ts";

/**
 * A media interaction of an audio with `autostart`, its attributes besides,
 * as the item renderer shows it, its audio, and the plays it reports.
 */
export async function placeAutostart(attributes: string): Promise<{
  component: HTMLElementTagNameMap["provatia-media-interaction"];
  media: HTMLAudioElement;
  played: number[];
}> {
  const placed = await placeInteraction(
    itemMarkup(
      `<qti-media-interaction response-identifier="RESPONSE" autostart="true" max-plays="1" ${attributes}><qti-prompt>Listen.</qti-prompt><audio src="/tone.wav"/></qti-media-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "provatia-media-interaction",
  );
  const media = placed.component.querySelector("audio");
  if (!media) {
    throw new Error("the interaction shows no audio");
  }
  // The audio's file is not served; a tenth of a second of silence stands in.
  media.src = silence(0.1);
  const played: number[] = [];
  placed.item.addEventListener(MediaPlayedEvent.type, (event) => {
    played.push(event.plays);
  });
  return { component: placed.component, media, played };
}
