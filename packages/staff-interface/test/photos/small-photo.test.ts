/**
 * The small copy of a photo, which the engine of each browser decodes, turns,
 * draws, and encodes in its own way.
 */
import { expect, test } from "vitest";

import { smallPhoto } from "../../src/screens/candidates/small-photo.ts";

/** What draws on a new canvas of `width` by `height` pixels. */
function drawing(
  width: number,
  height: number,
): OffscreenCanvasRenderingContext2D {
  const context = new OffscreenCanvas(width, height).getContext("2d");
  if (context === null) {
    throw new Error("the browser draws on no canvas");
  }
  return context;
}

/** The size of the picture in `file`, and the colour of a pixel of it. */
async function pictureIn(file: Blob | undefined) {
  if (file === undefined) {
    throw new Error("no copy was made");
  }
  const picture = await createImageBitmap(file);
  const { width, height } = picture;
  const context = drawing(width, height);
  context.drawImage(picture, 0, 0);
  return {
    size: [width, height],
    /** Its red, green, and blue. */
    colourAt: (x: number, y: number) => {
      const { data } = context.getImageData(x, y, 1, 1);
      return [...data.subarray(0, 3)] as [number, number, number];
    },
  };
}

/**
 * `jpeg` as a telephone held upright writes it: the picture lies on its side,
 * and the metadata before it says to turn it a quarter to the right (Exif
 * 2.32, 4.6.4, orientation 6).
 */
async function heldUpright(jpeg: Blob): Promise<Blob> {
  return new Blob([
    // Of one piece, as a file is: Firefox tells a picture by its first piece.
    Uint8Array.of(
      ...[0xff, 0xd8, 0xff, 0xe1, 0, 34],
      ...new TextEncoder().encode("Exif\0\0MM\0*"),
      ...[0, 0, 0, 8, 0, 1],
      ...[0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0],
      ...[0, 0, 0, 0],
    ),
    await jpeg.slice(2).arrayBuffer(),
  ]);
}

/** platform/staff-interface/candidates#Photos of a telephone on a slow line */
test("a photo of a telephone is sent small, and turned as its metadata says", async () => {
  const grain = drawing(128, 128);
  const noise = crypto.getRandomValues(new Uint8ClampedArray(4 * 128 * 128));
  grain.putImageData(new ImageData(noise, 128, 128), 0, 0);
  const photo = drawing(4000, 3000);
  photo.fillStyle = photo.createPattern(grain.canvas, "repeat") ?? "";
  photo.fillRect(0, 0, 4000, 3000);
  photo.fillStyle = "blue";
  photo.fillRect(0, 0, 1600, 3000);
  const file = await heldUpright(
    await photo.canvas.convertToBlob({ type: "image/jpeg", quality: 0.9 }),
  );
  expect(file.size).toBeGreaterThan(4_000_000);

  const copy = await smallPhoto(file);
  expect(copy?.type).toBe("image/jpeg");
  expect(copy?.size).toBeLessThan(100_000);
  const { size, colourAt } = await pictureIn(copy);
  expect(size).toEqual([300, 400]);
  const isBlue = ([red, , blue]: readonly number[]) =>
    Number(blue) - Number(red) > 200;
  expect([10, 140, 180, 390].map((y) => isBlue(colourAt(150, y)))).toEqual([
    true,
    true,
    false,
    false,
  ]);
});

test("a line of one pixel in eleven is neither lost nor broken", async () => {
  const photo = drawing(4032, 3024);
  photo.fillStyle = "white";
  photo.fillRect(0, 0, 4032, 3024);
  photo.fillStyle = "black";
  for (let x = 0; x < 4032; x += 11) {
    photo.fillRect(x, 0, 1, 3024);
  }
  const { colourAt } = await pictureIn(
    await smallPhoto(await photo.canvas.convertToBlob()),
  );
  const greys = Array.from({ length: 400 }, (_, x) => colourAt(x, 150)[0]);
  expect(Math.min(...greys)).toBeGreaterThan(200);
});

test("a small photo keeps its size, and is white where it is clear", async () => {
  const photo = drawing(120, 90);
  photo.fillStyle = "blue";
  photo.fillRect(40, 30, 40, 60);
  const { size, colourAt } = await pictureIn(
    await smallPhoto(await photo.canvas.convertToBlob()),
  );
  expect(size).toEqual([120, 90]);
  expect(colourAt(0, 0)).toEqual([255, 255, 255]);
});

test("a file that holds no picture has no copy", async () => {
  expect(await smallPhoto(new Blob(["NIS;Nama"]))).toBeUndefined();
});
