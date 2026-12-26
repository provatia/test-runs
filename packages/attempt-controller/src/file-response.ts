import { type QtiValue, UNKNOWN_MEDIA_TYPE } from "@provatia/kernel-client";

/**
 * Bytes converted to and from text in one call, a bound that keeps the
 * arguments of `String.fromCharCode` within an engine's call stack.
 */
const CONVERSION_CHUNK_BYTES = 0x8000;

/** A file a response holds with its bytes. */
export interface GivenFile {
  /** The file's name, where the interaction gives one. */
  readonly name: string | undefined;
  /** The file's bytes, in its media type. */
  readonly file: Blob;
}

/** `text` decoded from base64, or `undefined` when it is not base64. */
function decoded(text: string): Uint8Array<ArrayBuffer> | undefined {
  try {
    const binary = atob(text);
    const bytes = new Uint8Array(binary.length);
    for (let index = 0; index < binary.length; index++) {
      bytes[index] = binary.charCodeAt(index);
    }
    return bytes;
  } catch {
    // Not base64, so not the bytes of a file: the caller sends the value
    // in a save, which the kernel refuses.
    return undefined;
  }
}

/** The bytes of `file` in base64. */
async function base64(file: Blob): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  const chunks: string[] = [];
  for (let start = 0; start < bytes.length; start += CONVERSION_CHUNK_BYTES) {
    chunks.push(
      String.fromCharCode(
        ...bytes.subarray(start, start + CONVERSION_CHUNK_BYTES),
      ),
    );
  }
  return btoa(chunks.join(""));
}

/** The members of the file `value` holds, if it holds a single file. */
function fileOf(
  value: QtiValue | undefined,
): Readonly<Record<string, unknown>> | undefined {
  const file = value && "base" in value ? value.base?.["file"] : undefined;
  return typeof file === "object" && file !== null
    ? (file as Record<string, unknown>)
    : undefined;
}

/**
 * The member `name` of the file `value` holds, if it holds a single file with
 * one: its media type, its bytes in base64, its name, or the identifier by
 * which the kernel keeps it.
 */
export function fileMember(
  value: QtiValue | undefined,
  name: "mime" | "data" | "name" | "id",
): string | undefined {
  const member = fileOf(value)?.[name];
  return typeof member === "string" ? member : undefined;
}

/**
 * A response of base type file and single cardinality holding `file`: its
 * media type, its bytes in base64, as the JSON binding of QTI values writes
 * a file an interaction reports, and `name` where the file has one. A file
 * of a type the browser does not know is given as `application/octet-stream`.
 * The attempt controller uploads such a response.
 */
export async function fileValue(file: Blob, name?: string): Promise<QtiValue> {
  return {
    base: {
      file: {
        ...(name === undefined ? {} : { name }),
        mime: file.type === "" ? UNKNOWN_MEDIA_TYPE : file.type,
        data: await base64(file),
      },
    },
  };
}

/**
 * The file `value` holds with its media type in `mime` and its bytes in
 * base64 in `data`, as an upload or a drawing interaction reports one, which
 * the kernel takes as an upload rather than in a save.
 */
export function givenFile(value: QtiValue): GivenFile | undefined {
  const mime = fileMember(value, "mime");
  const data = fileMember(value, "data");
  const bytes = data === undefined ? undefined : decoded(data);
  return mime === undefined || bytes === undefined
    ? undefined
    : {
        name: fileMember(value, "name"),
        file: new Blob([bytes], { type: mime }),
      };
}

/**
 * `value`, a response that holds a single file, with `data`, the file's
 * bytes in base64, in place of any it held.
 */
export function withFileData(value: QtiValue, data: string): QtiValue {
  return { base: { file: { ...fileOf(value), data } } };
}
