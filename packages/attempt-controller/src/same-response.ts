import { jsonText, type QtiValue } from "@provatia/kernel-client";

import { fileMember } from "./file-response.js";

/**
 * What the kernel records of `value`, whether the candidate gave it or the
 * kernel gives it back: nothing for a string that is empty, alone or in a list
 * (interpretation INT-128 of the conformance suite), and of the fields of a
 * text interaction its `stringValue`, from which the kernel derives the others
 * (INT-039). A file is told by its media type and name, as the kernel gives
 * its bytes in no value.
 */
function recordedOf(value: QtiValue): readonly unknown[] {
  if ("record" in value) {
    const fields = value.record ?? [];
    const typed = fields.find(({ name }) => name === "stringValue");
    return typed === undefined
      ? fields.map(({ name, base }) => [name, Object.entries(base ?? {})])
      : recordedOf({ base: typed.base });
  }
  const mime = fileMember(value, "mime");
  if (mime !== undefined) {
    return [mime, fileMember(value, "name")];
  }
  const held =
    "list" in value
      ? Object.values(value.list ?? {}).flat()
      : Object.values(value.base ?? {});
  return held.filter((single) => single !== "" && single !== null);
}

/**
 * Whether `one` and `other` are the same response, each as the candidate gave
 * it or as the kernel gives it back. Two files that the kernel keeps are the
 * same by their identifier; one that it does not keep yet may be another's
 * where the media type and the name are the same.
 */
export function isSame(
  one: QtiValue | undefined,
  other: QtiValue | undefined,
): boolean {
  if (one === undefined || other === undefined) {
    return false;
  }
  const kept = [fileMember(one, "id"), fileMember(other, "id")];
  return kept.includes(undefined)
    ? jsonText(recordedOf(one)) === jsonText(recordedOf(other))
    : kept[0] === kept[1];
}
