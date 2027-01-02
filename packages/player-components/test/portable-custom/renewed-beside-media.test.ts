/**
 * A question that holds a portable custom interaction, whose frame is built
 * anew as the kernel renews the grants of its files, and a recording.
 */
import type { ItemKey } from "@provatia/kernel-client";
import { beforeAll, expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { MediaPlayedEvent } from "../../src/index.ts";
import { bodyRoot } from "../placed-item.ts";
import { playControl, recordingOf } from "../placed-recorded.ts";
import { silence } from "../silence.ts";
import {
  frameOf,
  itemMarkup,
  placePortableItem,
  portableInteraction,
} from "./placed-interaction.ts";

beforeAll(async () => {
  await commands.standIn();
  await commands.recordApiReports();
});

/** player/rendering#Addresses renewed while a recording plays */
test("a recording beside a portable custom interaction plays on as the grants of the files are renewed", async () => {
  const granted = (grant: string) =>
    itemMarkup("api").replace(
      "<qti-item-body>",
      `<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/><qti-item-body><img src="/v1/assets/${grant}/root/town.png" alt="A town"/><qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="1"><audio src="/v1/assets/${grant}/root/talk.wav"/></qti-media-interaction>`,
    );
  const item = placePortableItem(
    granted("grant-1"),
    portableInteraction("api"),
  );
  item.itemKey = "I1" as ItemKey;
  await item.updateComplete;
  const played: number[] = [];
  item.addEventListener(MediaPlayedEvent.type, ({ plays }) => {
    played.push(plays);
  });
  const media = await recordingOf(item);
  media.src = silence(6);
  await expect.poll(() => playControl(item)).toBeDefined();
  await userEvent.click(playControl(item) as Element);
  await expect.poll(() => played).toEqual([1]);
  const paused: string[] = [];
  media.addEventListener("pause", () => paused.push("pause"));
  const frame = frameOf(item);
  const reached = media.currentTime;

  item.markup = granted("grant-2");
  await expect.poll(() => frame.isConnected).toBe(false);
  await expect
    .poll(() => bodyRoot(item).querySelector("img")?.src)
    .toContain("grant-2");
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);
  expect(await recordingOf(item)).toBe(media);
  expect([paused, played]).toEqual([[], [1]]);
});
