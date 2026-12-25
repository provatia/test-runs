import { readFileSync } from "node:fs";

import { decodedPng, scanlines } from "@provatia/media-testing/png";
import { expect, test } from "vitest";

import { PLANET_IMAGES } from "../generate-planet-images.ts";

test.each(PLANET_IMAGES)(
  "the committed $file holds the pixels the generator draws",
  (image) => {
    const { header, scanlines: committed } = decodedPng(
      readFileSync(new URL(`../planets/images/${image.file}`, import.meta.url)),
    );
    expect(header.readUInt32BE(0)).toBe(image.width);
    expect(header.readUInt32BE(4)).toBe(image.height);
    expect([...header.subarray(8)]).toEqual([8, 2, 0, 0, 0]);
    expect(committed.equals(scanlines(image))).toBe(true);
  },
);
