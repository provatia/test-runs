/**
 * Draws the media files of the fixtures, of the gallery of
 * `@provatia/player-components`, and of `content/operations`, so that they
 * hold no third-party material: a canvas, a tone, a moon, a bright moon, and
 * the outline of a moon, each written to the files listed below.
 * Every run writes the same pixels and samples, which
 * `test/generate-media.test.ts` compares with the committed files.
 *
 * Usage: `pnpm generate-media`
 */
import { writeFileSync } from "node:fs";

import { type Color, type DrawnImage, png } from "@provatia/media-testing/png";
import { SAMPLE_RATE, wave } from "@provatia/media-testing/wave";

/** The frequency of the tone, in hertz: the A above middle C. */
const TONE_FREQUENCY = 440;

/**
 * The length of the tone, in seconds: short, so that a test plays it to its
 * end at once.
 */
const TONE_SECONDS = 0.25;

/**
 * The canvas of the drawing fixture: 300 by 200 pixels of paper, whose
 * size its item declares.
 */
const CANVAS: DrawnImage = {
  width: 300,
  height: 200,
  colorAt: () => [250, 249, 244],
};

/** A moon of 80 by 80 pixels: a disc of the colour `disc` on black. */
function moon(disc: Color): DrawnImage {
  return {
    width: 80,
    height: 80,
    colorAt: (x, y) =>
      (x - 39.5) ** 2 + (y - 39.5) ** 2 <= 38 ** 2 ? disc : [0, 0, 0],
  };
}

/** The moon: a grey disc, which an `object` of an image type shows. */
const MOON = moon([201, 198, 189]);

/** The bright moon: the disc in white, the high-contrast alternative of the moon. */
const BRIGHT_MOON = moon([255, 255, 255]);

/**
 * The outline of a moon, 80 by 80 pixels: a black ring 3 pixels wide on
 * white, the simplified graphic of the moon.
 */
const MOON_OUTLINE: DrawnImage = {
  width: 80,
  height: 80,
  colorAt: (x, y) => {
    const distance = Math.hypot(x - 39.5, y - 39.5);
    return distance <= 38 && distance > 35 ? [0, 0, 0] : [255, 255, 255];
  },
};

/**
 * The samples of the tone: a sine wave at half the full scale, as 8-bit
 * unsigned PCM, whose silence is 128.
 */
function toneSamples(): Buffer {
  const count = SAMPLE_RATE * TONE_SECONDS;
  const samples = Buffer.alloc(count);
  for (let index = 0; index < count; index += 1) {
    const phase = (2 * Math.PI * TONE_FREQUENCY * index) / SAMPLE_RATE;
    samples[index] = Math.round(128 + 63 * Math.sin(phase));
  }
  return samples;
}

/** The tone as the WAVE file the media fixture plays. */
export function tone(): Buffer {
  return Buffer.from(wave(toneSamples()));
}

/**
 * Each image and the files that hold it, by their paths from this directory:
 * the canvas also in the gallery of `@provatia/player-components`.
 */
const IMAGES: readonly (readonly [DrawnImage, readonly string[]])[] = [
  [
    CANVAS,
    [
      "fixtures/rendering/drawing/stroke/canvas.png",
      "fixtures/rendering/interactions/global-attributes/canvas.png",
      "fixtures/rendering/interactions/image-elements/map.png",
      "fixtures/rendering/suppressed-speech/interactions/canvas.png",
      "fixtures/rendering/catalog/interactions/canvas.png",
      "fixtures/runtime/drawing/canvas-format/canvas.png",
      "fixtures/runtime/outcome-processing/mapped-point/canvas.png",
      "fixtures/runtime/select-point/area-in-percentages/canvas.png",
      "../packages/player-components/gallery/images/canvas.png",
    ],
  ],
  [
    MOON,
    [
      "fixtures/rendering/html-subset/global-attributes/moon.png",
      "fixtures/rendering/html-subset/element-attributes/moon.png",
      "fixtures/rendering/magnification/text-and-non-text/moon.png",
      "fixtures/rendering/catalog/high-contrast/moon.png",
      "fixtures/rendering/catalog/simplified-graphics/moon.png",
      "fixtures/rendering/catalog/long-description-hidden/moon.png",
      "fixtures/rendering/catalog/long-description-shown/moon.png",
      "fixtures/rendering/suppressed-speech/content/moon.png",
      "fixtures/rendering/catalog/html-subset/moon.png",
    ],
  ],
  [BRIGHT_MOON, ["fixtures/rendering/catalog/high-contrast/bright-moon.png"]],
  [
    MOON_OUTLINE,
    ["fixtures/rendering/catalog/simplified-graphics/moon-outline.png"],
  ],
];

/** Each file that holds an image, by its path from this directory. */
export const IMAGE_FILES = IMAGES.flatMap(([image, files]) =>
  files.map((file) => ({ file, image })),
);

/** The files that hold the tone, by their paths from this directory. */
export const TONE_FILES = [
  "fixtures/rendering/media/max-plays/tone.wav",
  "fixtures/rendering/html-subset/element-attributes/tone.wav",
  "fixtures/rendering/interactions/global-attributes/tone.wav",
  "fixtures/rendering/interactions/attributes/tone.wav",
  "fixtures/rendering/media/loop/tone.wav",
  "fixtures/rendering/media/player-controls/tone.wav",
  "fixtures/rendering/catalog/audio-description/tone.wav",
  "fixtures/rendering/catalog/spoken/tone.wav",
  "fixtures/rendering/catalog/transcript/tone.wav",
  "fixtures/rendering/suppressed-speech/interactions/tone.wav",
  "fixtures/rendering/catalog/interactions/tone.wav",
  "../packages/player-components/gallery/sounds/tone.wav",
  "../content/operations/sounds/tone.wav",
];

if (import.meta.main) {
  for (const { file, image } of IMAGE_FILES) {
    writeFileSync(new URL(file, import.meta.url), png(image));
  }
  for (const file of TONE_FILES) {
    writeFileSync(new URL(file, import.meta.url), tone());
  }
}
