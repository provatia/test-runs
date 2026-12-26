/**
 * ZIP archives, as far as a workbook needs them: its files are written and
 * read whole, deflated by the browser's own streams (PKWARE's APPNOTE 6.3,
 * sections 4.3 and 4.4).
 */

/** A file of an archive that is written: its path, and its text in pieces. */
export interface ArchivedFile {
  readonly path: string;
  readonly text: Iterable<string>;
}

const LOCAL_HEADER = 0x04_03_4b_50;
const CENTRAL_HEADER = 0x02_01_4b_50;
const END_OF_ARCHIVE = 0x06_05_4b_50;
/** The bytes of the record that ends an archive, and of its longest comment. */
const END_BYTES = 22;
const MAX_COMMENT_BYTES = 0xff_ff;
/** The version a reader needs for deflated files: 2.0. */
const VERSION = 20;
/** The flag of a path in UTF-8. */
const UTF_8 = 0x08_00;
const STORED = 0;
const DEFLATED = 8;
/** 1 January 1980, the first day an archive can state. */
const DAY = 0x00_21;

/** An archive that cannot be read, or that holds more than it may. */
class ArchiveError extends Error {}

/** What each byte does to a CRC-32 (ISO 3309). */
const CRC_TABLE = Uint32Array.from({ length: 256 }, (_, byte) => {
  let crc = byte;
  for (let bit = 0; bit < 8; bit += 1) {
    crc = crc & 1 ? (crc >>> 1) ^ 0xed_b8_83_20 : crc >>> 1;
  }
  return crc;
});

/** The numbers `fields`, each `[value, bytes]`, one after the other. */
function record(fields: readonly (readonly [number, 2 | 4])[]) {
  const view = new DataView(
    new ArrayBuffer(fields.reduce((sum, [, bytes]) => sum + bytes, 0)),
  );
  let place = 0;
  for (const [value, bytes] of fields) {
    if (bytes === 2) {
      view.setUint16(place, value, true);
    } else {
      view.setUint32(place, value, true);
    }
    place += bytes;
  }
  return view.buffer;
}

/** The archive of `files`, of the media type `type`. */
export async function writeArchive(
  files: readonly ArchivedFile[],
  type: string,
): Promise<Blob> {
  const parts: BlobPart[] = [];
  const directory: BlobPart[] = [];
  let offset = 0;
  let directoryBytes = 0;
  for (const { path, text } of files) {
    let crc = 0xff_ff_ff_ff;
    let size = 0;
    const encoder = new TextEncoder();
    const pieces = text[Symbol.iterator]();
    const bytes = new ReadableStream<Uint8Array<ArrayBuffer>>({
      pull(controller) {
        const next = pieces.next();
        if (next.done === true) {
          controller.close();
          return;
        }
        const piece = encoder.encode(next.value);
        for (const byte of piece) {
          crc = (crc >>> 8) ^ (CRC_TABLE[(crc ^ byte) & 0xff] ?? 0);
        }
        size += piece.length;
        controller.enqueue(piece);
      },
    });
    const deflated = await new Response(
      bytes.pipeThrough(new CompressionStream("deflate-raw")),
    ).blob();
    const name = encoder.encode(path);
    const described = [
      [VERSION, 2],
      [UTF_8, 2],
      [DEFLATED, 2],
      [0, 2],
      [DAY, 2],
      [(crc ^ 0xff_ff_ff_ff) >>> 0, 4],
      [deflated.size, 4],
      [size, 4],
      [name.length, 2],
      [0, 2],
    ] as const;
    const header = record([[LOCAL_HEADER, 4], ...described]);
    const central = record([
      [CENTRAL_HEADER, 4],
      [VERSION, 2],
      ...described,
      [0, 2],
      [0, 2],
      [0, 2],
      [0, 4],
      [offset, 4],
    ]);
    parts.push(header, name, deflated);
    directory.push(central, name);
    offset += header.byteLength + name.length + deflated.size;
    directoryBytes += central.byteLength + name.length;
  }
  const end = record([
    [END_OF_ARCHIVE, 4],
    [0, 2],
    [0, 2],
    [files.length, 2],
    [files.length, 2],
    [directoryBytes, 4],
    [offset, 4],
    [0, 2],
  ]);
  return new Blob([...parts, ...directory, end], { type });
}

/** Reads the files of an archive as text, by path. */
export interface ArchiveReader {
  /** The text of the file at `path`, or `undefined` for none. */
  readonly text: (path: string) => Promise<string | undefined>;
}

/**
 * The archive `file`, whose files may hold `maxBytes` together once they are
 * inflated: a small archive can inflate to any size, and is given up as it
 * passes the bound, whatever its directory says of it.
 *
 * @throws {ArchiveError} when `file` is no archive.
 */
export async function openArchive(
  file: Blob,
  maxBytes: number,
): Promise<ArchiveReader> {
  const tail = new DataView(
    await file.slice(-(END_BYTES + MAX_COMMENT_BYTES)).arrayBuffer(),
  );
  let end = tail.byteLength - END_BYTES;
  while (end >= 0 && tail.getUint32(end, true) !== END_OF_ARCHIVE) {
    end -= 1;
  }
  if (end < 0) {
    throw new ArchiveError("the file is no ZIP archive");
  }
  const count = tail.getUint16(end + 10, true);
  const start = tail.getUint32(end + 16, true);
  const directory = new DataView(
    await file
      .slice(start, start + tail.getUint32(end + 12, true))
      .arrayBuffer(),
  );
  const files = new Map<
    string,
    { readonly method: number; readonly size: number; readonly offset: number }
  >();
  let place = 0;
  for (let index = 0; index < count; index += 1) {
    if (
      place + 46 > directory.byteLength ||
      directory.getUint32(place, true) !== CENTRAL_HEADER
    ) {
      throw new ArchiveError("the directory of the archive is broken");
    }
    const nameBytes = directory.getUint16(place + 28, true);
    const path = new TextDecoder().decode(
      directory.buffer.slice(place + 46, place + 46 + nameBytes),
    );
    files.set(path, {
      method: directory.getUint16(place + 10, true),
      size: directory.getUint32(place + 20, true),
      offset: directory.getUint32(place + 42, true),
    });
    place +=
      46 +
      nameBytes +
      directory.getUint16(place + 30, true) +
      directory.getUint16(place + 32, true);
  }
  let left = maxBytes;
  return {
    text: async (path) => {
      const held = files.get(path);
      if (held === undefined) {
        return undefined;
      }
      const header = new DataView(
        await file.slice(held.offset, held.offset + 30).arrayBuffer(),
      );
      if (
        header.byteLength < 30 ||
        header.getUint32(0, true) !== LOCAL_HEADER ||
        (held.method !== STORED && held.method !== DEFLATED)
      ) {
        throw new ArchiveError(`${path} cannot be read`);
      }
      const from =
        held.offset +
        30 +
        header.getUint16(26, true) +
        header.getUint16(28, true);
      const packed = file.slice(from, from + held.size).stream();
      const decoder = new TextDecoder();
      let text = "";
      const reader = (
        held.method === STORED
          ? packed
          : packed.pipeThrough(new DecompressionStream("deflate-raw"))
      ).getReader();
      for (;;) {
        const { done, value } = await reader.read();
        if (done) {
          return text + decoder.decode();
        }
        left -= value.length;
        if (left < 0) {
          await reader.cancel();
          throw new ArchiveError("the archive holds more than it may");
        }
        text += decoder.decode(value, { stream: true });
      }
    },
  };
}
