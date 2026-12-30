/**
 * The copy of a photo that is sent: the platform keeps no more of one, and a
 * class of photos as a telephone takes them would be an hour on a slow line.
 */

/** The pixels of its longer side at most, as many as the platform keeps. */
const SIDE_PIXELS = 400;

/**
 * `photo` with `side` pixels on its longer side, on white where it is clear.
 * It is halved on the way there: Firefox and Safari leave most pixels out of
 * a picture they draw much smaller in one step, and fine lines break. The
 * first step may be a longer one, so that a photo of 50 million pixels takes
 * no canvas of as many.
 */
function drawn(photo: ImageBitmap, side: number): OffscreenCanvas {
  const scale = side / Math.max(photo.width, photo.height);
  const larger =
    scale < 1 / 2 && side < 8 * SIDE_PIXELS ? drawn(photo, 2 * side) : photo;
  const canvas = new OffscreenCanvas(
    Math.max(1, Math.round(photo.width * scale)),
    Math.max(1, Math.round(photo.height * scale)),
  );
  const context = canvas.getContext("2d");
  if (context === null) {
    throw new Error("the browser draws on no canvas");
  }
  context.fillStyle = "white";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(larger, 0, 0, canvas.width, canvas.height);
  return canvas;
}

/**
 * The small copy of the photo `file`, a JPEG turned as the file says, or
 * `undefined` where the browser finds no picture in it.
 */
export async function smallPhoto(file: Blob): Promise<Blob | undefined> {
  const photo = await createImageBitmap(file).catch(() => undefined);
  if (photo === undefined) {
    return undefined;
  }
  const longer = Math.max(photo.width, photo.height);
  const copy = drawn(photo, Math.min(SIDE_PIXELS, longer));
  photo.close();
  return copy.convertToBlob({ type: "image/jpeg", quality: 0.92 });
}
