/**
 * A PDF document of score reports read back, in the form in which the
 * assessment platform writes one: what each page says to a screen reader,
 * and its QR code to a decoder that sees it as large as it is printed.
 */
import { createPublicKey, verify } from "node:crypto";
import { inflateSync } from "node:zlib";
import decodeQR from "qr/decode.js";

/** A page of a document. */
export interface DocumentPage {
  /** The text of each heading, paragraph, and cell, in the order read. */
  readonly texts: readonly string[];
  /** What its QR code says, if it has one. */
  readonly qrCode: string | undefined;
}

/** The dots a printer sets an inch, and the points of a page. */
const PRINTED = { dots: 300, points: 72 };

/** The modules of white around a QR code (ISO/IEC 18004, 6.3.8). */
const QUIET_ZONE = 4;

/** An object of a document: its text, and its stream where it has one. */
interface PdfObject {
  readonly text: string;
  readonly stream: Buffer | undefined;
}

/** The numbers of the objects that `text` refers to, in their order. */
function referred(text: string): readonly number[] {
  return [...text.matchAll(/(\d+) 0 R/g)].map(([, number]) => Number(number));
}

/** The number of the object that `key` of `text` refers to. */
function referredBy(text: string, key: string): number {
  return Number(new RegExp(`/${key} (\\d+) 0 R`).exec(text)?.[1]);
}

/**
 * Where each object of the document of `text` begins, by its number, from the
 * sections of its table, of which each names the one before it, and the number
 * of its catalog. An entry of the table takes 20 bytes (ISO 32000-1, 7.5.4).
 */
function tableOf(text: string) {
  const offsets = new Map<number, number>();
  let root = Number.NaN;
  let section = /startxref\n(\d+)\n%%EOF\s*$/.exec(text)?.[1];
  while (section !== undefined) {
    const at = Number(section);
    const [head, first, count] =
      /^xref\n(\d+) (\d+)\n/.exec(text.slice(at, at + 40)) ?? [];
    if (head === undefined) {
      throw new Error(`no section of the table is at ${section}`);
    }
    const end = at + head.length + 20 * Number(count);
    for (let entry = at + head.length; entry < end; entry += 20) {
      const number = Number(first) + (entry - at - head.length) / 20;
      offsets.set(number, Number(text.slice(entry, entry + 10)));
    }
    const trailer = text.slice(end, text.indexOf("startxref", end));
    root = referredBy(trailer, "Root");
    section = /\/Prev (\d+)/.exec(trailer)?.[1];
  }
  return { offsets, root };
}

/** The objects of `document`, by their numbers, and that of its catalog. */
function objectsOf(document: Buffer) {
  const text = document.toString("latin1");
  const { offsets, root } = tableOf(text);
  const read = (number: number): PdfObject => {
    const offset = offsets.get(number);
    if (offset === undefined) {
      throw new Error(`the document has no object ${String(number)}`);
    }
    const from = text.indexOf("obj\n", offset) + "obj\n".length;
    const end = text.indexOf("\nendobj", from);
    const at = text.indexOf("\nstream\n", from);
    if (at === -1 || at > end) {
      return { text: text.slice(from, end), stream: undefined };
    }
    const held = text.slice(from, at);
    const begins = at + "\nstream\n".length;
    const length = Number(/\/Length (\d+)/.exec(held)?.[1]);
    return {
      text: held,
      stream: inflateSync(document.subarray(begins, begins + length)),
    };
  };
  return { read, root };
}

/** The text of each code of the font whose `ToUnicode` map is `map`. */
function unicodeOf(map: string): ReadonlyMap<number, string> {
  const texts = new Map<number, string>();
  const textOf = (hexadecimal: string) =>
    Buffer.from(hexadecimal, "hex").swap16().toString("utf16le");
  for (const [, code = "", text = ""] of map.matchAll(
    /^<([0-9A-F]{4})> <([0-9A-F]+)>$/gm,
  )) {
    texts.set(parseInt(code, 16), textOf(text));
  }
  return texts;
}

/**
 * The codes of two bytes each that the strings of `shown` hold, in which a
 * pair of parentheses stands as it is (ISO 32000-1, 7.3.4.2).
 */
function codesOf(shown: string): readonly number[] {
  const bytes: number[] = [];
  const escapes = new Map(Object.entries({ n: 10, r: 13, t: 9, b: 8, f: 12 }));
  let open = 0;
  for (const [token, octal, escaped] of shown.matchAll(
    /\\([0-7]{1,3})|\\([^])|[^]/g,
  )) {
    open -= token === ")" ? 1 : 0;
    if (open > 0) {
      bytes.push(
        octal === undefined
          ? (escapes.get(escaped ?? "") ?? (escaped ?? token).charCodeAt(0))
          : parseInt(octal, 8),
      );
    }
    open += token === "(" ? 1 : 0;
  }
  return bytes.flatMap((byte, index) =>
    index % 2 === 0 ? [256 * byte + (bytes[index + 1] ?? 0)] : [],
  );
}

/** What a decoder reads of the QR code that `contents` draw, if any. */
function qrCodeOf(contents: string): string | undefined {
  const [, module, path = ""] =
    /q ([\d.]+) 0 0 -\1 [\d.]+ [\d.]+ cm 0 G ((?:\d+ \d+ [ml]\s)+)S/.exec(
      contents,
    ) ?? [];
  if (module === undefined) {
    return undefined;
  }
  const strokes = [...path.matchAll(/(\d+) (\d+) m (\d+) \2 l/g)].map(
    ([, from, row, to]) => [Number(row), Number(from), Number(to)] as const,
  );
  const modules = 1 + Math.max(...strokes.map(([row]) => row));
  const dark = Array.from({ length: modules }, () => new Set<number>());
  for (const [row, from, to] of strokes) {
    for (let column = from; column < to; column += 1) {
      dark[row]?.add(column);
    }
  }
  const dots = (Number(module) * PRINTED.dots) / PRINTED.points;
  const side = Math.round((modules + 2 * QUIET_ZONE) * dots);
  const moduleAt = (dot: number) => Math.floor((dot + 0.5) / dots) - QUIET_ZONE;
  const data = new Uint8Array(4 * side * side).fill(255);
  for (let y = 0; y < side; y += 1) {
    for (let x = 0; x < side; x += 1) {
      if (dark[moduleAt(y)]?.has(moduleAt(x)) === true) {
        data.fill(0, 4 * (y * side + x), 4 * (y * side + x) + 3);
      }
    }
  }
  return decodeQR({ width: side, height: side, data });
}

/** The pages of `document`, in their order. */
export function readReportDocument(document: Buffer): readonly DocumentPage[] {
  const { read, root } = objectsOf(document);
  const catalog = read(root).text;
  const structure = read(referredBy(catalog, "StructTreeRoot")).text;
  // The elements that hold the marked content of each page, by the page's
  // number (ISO 32000-1, 14.7.4.4).
  const [, numbered = ""] = /\/Nums\[([^\]]*)\]/.exec(structure) ?? [];
  const holding = new Map(
    [...numbered.matchAll(/(\d+) (\d+) 0 R/g)].map(([, page, elements]) => [
      Number(page),
      referred(read(Number(elements)).text),
    ]),
  );
  const pages = read(referredBy(catalog, "Pages")).text;
  return referred(pages).map((number) => {
    const page = read(number).text;
    const { stream } = read(referredBy(page, "Contents"));
    const contents = stream?.toString("latin1") ?? "";
    const resources = read(referredBy(page, "Resources")).text;
    const fonts = new Map(
      [...resources.matchAll(/\/(f\d+) (\d+) 0 R/g)].map(([, name, font]) => {
        const map = read(referredBy(read(Number(font)).text, "ToUnicode"));
        return [name, unicodeOf(map.stream?.toString("latin1") ?? "")] as const;
      }),
    );
    const elements = holding.get(
      Number(/\/StructParents (\d+)/.exec(page)?.[1]),
    );
    const texts = new Map<number | undefined, string>();
    for (const [, content, shown = ""] of contents.matchAll(
      /<<\/MCID (\d+)>>BDC([^]*?)EMC/g,
    )) {
      const text = [...shown.matchAll(/\/(f\d+) [\d.]+ Tf([^]*?)\nET/g)]
        .flatMap(([, font, strings = ""]) =>
          codesOf(strings).map((code) => fonts.get(font)?.get(code)),
        )
        .join("");
      const element = elements?.[Number(content)];
      texts.set(element, (texts.get(element) ?? "") + text);
    }
    return {
      texts: [...texts.values()].filter((text) => text !== ""),
      qrCode: qrCodeOf(contents),
    };
  });
}

/** Whether `statement`, a JWS in compact form, verifies with `key`. */
export function verifies(statement: string, key: JsonWebKey): boolean {
  const [header = "", payload = "", signature = ""] = statement.split(".");
  return verify(
    null,
    Buffer.from(`${header}.${payload}`),
    createPublicKey({ key, format: "jwk" }),
    Buffer.from(signature, "base64url"),
  );
}
