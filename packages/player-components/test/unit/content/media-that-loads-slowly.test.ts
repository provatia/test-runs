/**
 * A recording that starts by itself, on a slow network: the first question of
 * the page, whose code for media has yet to load, and a later one.
 */
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { pause, playControls, recordingOf } from "../../placed-recorded.ts";

/** The address of a recording whose file neither comes nor fails to. */
function neverLoaded(): string {
  const address = URL.createObjectURL(new MediaSource());
  onTestFinished(() => URL.revokeObjectURL(address));
  return address;
}

/** player/rendering#Recording that starts by itself on a slow network */
test.each(["the first question", "a later question"])(
  "while the recording of %s loads, no control is offered to start what starts by itself",
  async () => {
    const item = placeItem(itemMarkup("<p>Before</p>"));
    await item.updateComplete;
    // Pressed in, the page may start media by itself.
    await userEvent.click(item);
    item.markup = itemMarkup(`<audio src="${neverLoaded()}" autoplay="true"/>`);
    await item.updateComplete;
    const media = await recordingOf(item);
    await expect
      .poll(() => bodyRoot(item).querySelector("provatia-media-start:defined"))
      .not.toBeNull();
    await pause();
    expect([media.paused, media.error, playControls(item)]).toEqual([
      false,
      null,
      [],
    ]);
  },
);
