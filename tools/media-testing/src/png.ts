/**
 * Encoding images drawn pixel by pixel as PNG files, for the scripts that
 * draw the committed images of the repository's content and fixtures and for
 * the tests that decode those images or draw one of their own.
 */
import { crc32, deflateSync, inflateSync } from "node:zlib";

/** An 8-bit RGB colour. */
export type Color = readonly [number, number, number];

/** An image, by its size in pixels and the colour of each pixel. */
export interface DrawnImage {
  readonly width: number;
  readonly height: number;
  readonly colorAt: (x: number, y: number) => Color;
}

/** A PNG chunk of `type` holding `data`, with its length and checksum. */
function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const typeAndData = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(typeAndData));
  return Buffer.concat([length, typeAndData, checksum]);
}

/**
 * The scanlines of `image`, as a PNG of 8-bit RGB pixels holds them once
 * inflated: each row starts with the filter type 0, none.
 */
export function scanlines({ width, height, colorAt }: DrawnImage): Buffer {
  const rowLength = width * 3 + 1;
  const pixels = Buffer.alloc(rowLength * height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      pixels.set(colorAt(x, y), y * rowLength + 1 + x * 3);
    }
  }
  return pixels;
}

/** `image` as a PNG file of 8-bit RGB pixels. */
export function png(image: DrawnImage): Buffer {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(image.width, 0);
  header.writeUInt32BE(image.height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(scanlines(image), { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/**
 * The header and the inflated scanlines of the PNG file `file`, which the
 * tests of the scripts compare with what the scripts draw.
 */
export function decodedPng(file: Buffer): {
  header: Buffer;
  scanlines: Buffer;
} {
  const data: Buffer[] = [];
  let header: Buffer = Buffer.alloc(0);
  // The 8-byte signature, then chunks of length, type, data, and checksum.
  for (let offset = 8; offset < file.length;) {
    const length = file.readUInt32BE(offset);
    const type = file.toString("ascii", offset + 4, offset + 8);
    const content = file.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      header = content;
    } else if (type === "IDAT") {
      data.push(content);
    }
    offset += 12 + length;
  }
  return { header, scanlines: inflateSync(Buffer.concat(data)) };
}
