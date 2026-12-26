/**
 * The photos of a class as they are chosen: whose each is, by the name of its
 * file, and which files are left out, and why.
 */
import type { Answer, ListedCandidateRecord } from "@provatia/platform-client";

import { request } from "../../api/api.ts";
import { type ListPage, withParameter } from "../../api/lists.ts";
import type { CandidatesStrings } from "../../locales/part-strings.ts";
import { smallPhoto } from "./small-photo.ts";

/** A photo to be stored, and the candidate whose reference names its file. */
export interface NamedPhoto {
  readonly file: string;
  /** What is stored of it. */
  readonly copy: Blob;
  readonly candidate: ListedCandidateRecord;
}

/** A file that is left out. */
export interface LeftOutFile {
  readonly file: string;
  /** Why it is, in `words`. */
  readonly why: (words: CandidatesStrings) => string;
}

/** `file` as it is left out where nobody has the reference that names it. */
export function ofNobody(file: string): LeftOutFile {
  return { file, why: ({ photos }) => photos.nobody };
}

/**
 * The candidate record whose reference is `reference`, or else that in
 * capitals, if one is.
 */
async function candidateOf(
  reference: string,
  signal: AbortSignal,
): Promise<Answer<ListedCandidateRecord | undefined>> {
  for (const each of new Set([reference, reference.toUpperCase()])) {
    const answer = await request<ListPage<ListedCandidateRecord>>(
      "GET",
      withParameter("/v1/candidate-records", "reference", each),
      { signal },
    );
    // A name that can be no reference is refused as such.
    if (!answer.ok && answer.status !== 422) {
      return answer;
    }
    const [candidate] = answer.ok ? answer.value.data : [];
    if (candidate !== undefined) {
      return { ok: true, value: candidate };
    }
  }
  return { ok: true, value: undefined };
}

/** What `file` is: a photo of a candidate, or left out. */
export async function readPhoto(
  file: File,
  signal: AbortSignal,
): Promise<Answer<NamedPhoto | LeftOutFile>> {
  const { name } = file;
  const copy = await smallPhoto(file);
  if (copy === undefined) {
    return { ok: true, value: { file: name, why: (words) => words.notAPhoto } };
  }
  const candidate = await candidateOf(
    name.replace(/\.[a-z]+$/i, "").trim(),
    signal,
  );
  if (!candidate.ok) {
    return candidate;
  }
  return {
    ok: true,
    value:
      candidate.value === undefined
        ? ofNobody(name)
        : { file: name, copy, candidate: candidate.value },
  };
}

/**
 * The photos and the files left out of what was `read`, in the order chosen:
 * of two photos of one candidate the first stays.
 */
export function sorted(read: readonly (NamedPhoto | LeftOutFile)[]): {
  readonly photos: readonly NamedPhoto[];
  readonly leftOut: readonly LeftOutFile[];
} {
  const photos = new Map<string, NamedPhoto>();
  const leftOut: LeftOutFile[] = [];
  for (const each of read) {
    if ("why" in each) {
      leftOut.push(each);
      continue;
    }
    const first = photos.get(each.candidate.id);
    if (first === undefined) {
      photos.set(each.candidate.id, each);
    } else {
      leftOut.push({
        file: each.file,
        why: (words) => words.photos.second(first.file, first.candidate.name),
      });
    }
  }
  return { photos: [...photos.values()], leftOut };
}
