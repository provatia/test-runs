import { givenFile } from "@provatia/attempt-controller";
import type { FileId, QtiValue } from "@provatia/kernel-client";

import { valuesOf } from "../content/response-values.js";
import { RetrieveFileEvent } from "../events.js";

/** A file in a response, with its bytes in base64 or its identifier. */
export interface HeldFile {
  readonly id?: FileId;
  readonly data?: string;
}

/**
 * The bytes of the file that `response`, that of `interaction`, holds: those
 * given with it, or else those the host gives of the file it names. Rejects
 * where no host gives them.
 */
export async function heldBytes(
  interaction: Element,
  response: QtiValue | undefined,
): Promise<Blob> {
  const given = response === undefined ? undefined : givenFile(response);
  if (given !== undefined) {
    return given.file;
  }
  const [file] = valuesOf(response, "file") as HeldFile[];
  if (file?.id !== undefined) {
    const asked = new RetrieveFileEvent(file.id);
    interaction.dispatchEvent(asked);
    if (asked.bytes !== undefined) {
      return asked.bytes;
    }
  }
  throw new TypeError("no host gives the bytes of the file");
}
