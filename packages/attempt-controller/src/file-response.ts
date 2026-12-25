import {
  type FileId,
  type QtiValue,
  UNKNOWN_MEDIA_TYPE,
} from "@provatia/kernel-client";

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
export async function base64(file: Blob): Promise<string> {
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
  value: QtiValue,
): Readonly<Record<string, unknown>> | undefined {
  const file = "base" in value ? value.base?.["file"] : undefined;
  return typeof file === "object" && file !== null
    ? (file as Record<string, unknown>)
    : undefined;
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
  const { name, mime, data } = fileOf(value) ?? {};
  const bytes = typeof data === "string" ? decoded(data) : undefined;
  return typeof mime !== "string" || bytes === undefined
    ? undefined
    : {
        name: typeof name === "string" ? name : undefined,
        file: new Blob([bytes], { type: mime }),
      };
}

/** The bytes in base64 of the file `value` holds, if it holds them. */
export function fileData(value: QtiValue): string | undefined {
  const { data } = fileOf(value) ?? {};
  return typeof data === "string" ? data : undefined;
}

/** The candidate file `value` names by its `id`, if it names one. */
export function fileIdentifier(value: QtiValue): FileId | undefined {
  const { id } = fileOf(value) ?? {};
  // A file identifier names a file of one kind, which the kernel gives.
  return typeof id === "string" ? (id as FileId) : undefined;
}

/**
 * The candidate file `value` refers to by its `id` without holding its
 * bytes, as the kernel records a file response, if it is one.
 */
export function fileReference(value: QtiValue): FileId | undefined {
  return fileData(value) === undefined ? fileIdentifier(value) : undefined;
}

/**
 * `value`, a response that holds a single file, with `data`, the file's
 * bytes in base64, in place of any it held.
 */
export function withFileData(value: QtiValue, data: string): QtiValue {
  return { base: { file: { ...fileOf(value), data } } };
}
