import { expect, test } from "vitest";

import {
  mayPause,
  mediaPlayerVocabulary,
} from "../../../src/interactions/media-player-vocabulary.ts";

/** A `qti-media-interaction` carrying `attributes`. */
function interaction(attributes: Record<string, string>): Element {
  const element = document.createElementNS(
    "http://www.imsglobal.org/xsd/imsqtiasi_v3p0",
    "qti-media-interaction",
  );
  for (const [name, value] of Object.entries(attributes)) {
    element.setAttribute(name, value);
  }
  return element;
}

test("a media interaction without the attributes offers the default controls and pauses without limit", () => {
  expect(mediaPlayerVocabulary(interaction({}))).toEqual({
    controls: new Set(["play", "captions", "audioDescription"]),
    pauseDelay: 0,
    pauseDuration: undefined,
    pauseCount: undefined,
  });
});

test("the controls attribute names the controls, default standing for the default set and none for none", () => {
  const controls = (value: string) =>
    mediaPlayerVocabulary(
      interaction({ "data-qti-media-player-controls": value }),
    ).controls;
  expect(controls("play rewind")).toEqual(new Set(["play", "rewind"]));
  expect(controls(" default  rewind ")).toEqual(
    new Set(["play", "captions", "audioDescription", "rewind"]),
  );
  expect(controls("captions seek")).toEqual(new Set(["captions"]));
  expect(controls("none")).toEqual(new Set());
});

test("the pause attributes give seconds of at least 0 and a whole count above 0, and other values nothing", () => {
  const timed = mediaPlayerVocabulary(
    interaction({
      "data-qti-media-player-pause-delay": "1.5",
      "data-qti-media-player-pause-duration": "10",
      "data-qti-media-player-pause-count": "2",
    }),
  );
  expect([timed.pauseDelay, timed.pauseDuration, timed.pauseCount]).toEqual([
    1.5, 10, 2,
  ]);
  const refused = mediaPlayerVocabulary(
    interaction({
      "data-qti-media-player-pause-delay": "-1",
      "data-qti-media-player-pause-duration": "soon",
      "data-qti-media-player-pause-count": "0.5",
    }),
  );
  expect([
    refused.pauseDelay,
    refused.pauseDuration,
    refused.pauseCount,
  ]).toEqual([0, undefined, undefined]);
  const blank = (value: string) =>
    mediaPlayerVocabulary(
      interaction({ "data-qti-media-player-pause-duration": value }),
    ).pauseDuration;
  expect([blank(""), blank(" ")]).toEqual([undefined, undefined]);
});

test("a play is paused only as often as the pause count allows", () => {
  const twice = mediaPlayerVocabulary(
    interaction({ "data-qti-media-player-pause-count": "2" }),
  );
  expect([0, 1, 2].map((pauses) => mayPause(twice, pauses))).toEqual([
    true,
    true,
    false,
  ]);
  expect(mayPause(mediaPlayerVocabulary(interaction({})), 99)).toBe(true);
});
