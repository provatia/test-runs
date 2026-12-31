import { readdirSync, readFileSync } from "node:fs";

import { decodedPng, scanlines } from "@provatia/media-testing/png";
import { expect, test } from "vitest";

import { IMAGE_FILES, tone, TONE_FILES } from "../generate-media.ts";

/** The bytes of the file at `path` from the directory of the script. */
function committed(path: string): Buffer {
  return readFileSync(new URL(`../${path}`, import.meta.url));
}

test.each(IMAGE_FILES)(
  "the committed $file holds the pixels the generator draws",
  ({ file, image }) => {
    const { header, scanlines: drawn } = decodedPng(committed(file));
    expect(header.readUInt32BE(0)).toBe(image.width);
    expect(header.readUInt32BE(4)).toBe(image.height);
    expect([...header.subarray(8)]).toEqual([8, 2, 0, 0, 0]);
    expect(drawn.equals(scanlines(image))).toBe(true);
  },
);

test.each(TONE_FILES)(
  "the committed %s holds the samples the generator writes",
  (file) => {
    expect(committed(file).equals(tone())).toBe(true);
  },
);

test("the generator writes every PNG image and WAVE file of the fixtures", () => {
  const drawn = [...IMAGE_FILES.map(({ file }) => file), ...TONE_FILES];
  const fixtures = new URL("../fixtures", import.meta.url);
  const held = readdirSync(fixtures, { recursive: true, encoding: "utf8" })
    .filter((file) => /\.(png|wav)$/.test(file))
    .map((file) => `fixtures/${file}`);
  expect(held).not.toHaveLength(0);
  expect(held.filter((file) => !drawn.includes(file))).toEqual([]);
});
