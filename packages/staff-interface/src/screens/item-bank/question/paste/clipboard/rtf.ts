/**
 * The pictures of a text in RTF. A word processor names a picture in its HTML
 * by a file of the author's computer, which no page may read, and has its
 * bytes in the RTF beside it, as hexadecimal digits.
 */

/** What begins the group of a picture, or of what stands for one elsewhere. */
const PICTURE =
  /\{(?:\\\*)?\\(pict|nonshppict|shprslt|mmathPict|listpicture)(?![a-zA-Z])/g;

/** Where the group of `rtf` that begins at `start` ends. */
function endOfGroup(rtf: string, start: number): number {
  const brace = /[{}]|\\[^]/g;
  brace.lastIndex = start;
  let depth = 0;
  for (let found = brace.exec(rtf); found; found = brace.exec(rtf)) {
    depth += found[0] === "{" ? 1 : found[0] === "}" ? -1 : 0;
    if (depth === 0) {
      return brace.lastIndex;
    }
  }
  return rtf.length;
}

/** The bytes that `digits` state, two hexadecimal ones each. */
function bytesOf(digits: string): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(Math.floor(digits.length / 2));
  for (let index = 0; index < bytes.length; index += 1) {
    bytes[index] = parseInt(digits.slice(2 * index, 2 * index + 2), 16);
  }
  return bytes;
}

/** The picture that `group` holds, if it is a PNG or a JPEG. */
function pictureOf(group: string): File | undefined {
  const kind = /\\(png|jpeg)blip(?![a-z])/.exec(group)?.[1];
  if (kind === undefined) {
    return undefined;
  }
  // The digits stand last, behind the groups and the words that describe them.
  const last = group.slice(group.lastIndexOf("}", group.length - 2) + 1, -1);
  const digits = last
    .slice(Math.max(last.lastIndexOf("\\"), 0))
    .replace(/^\\[a-z]+(?:-?\d+)?/, "")
    .replaceAll(/\s+/g, "");
  return new File([bytesOf(digits)], kind, { type: `image/${kind}` });
}

/**
 * The pictures of `rtf` in their order, `undefined` for each of a kind that no
 * question takes. The copies for programs that read no newer kind, and the
 * pictures of formulas and of the bullets of lists, are none of them.
 */
export function picturesIn(rtf: string): readonly (File | undefined)[] {
  const pictures: (File | undefined)[] = [];
  PICTURE.lastIndex = 0;
  for (let found = PICTURE.exec(rtf); found; found = PICTURE.exec(rtf)) {
    const end = endOfGroup(rtf, found.index);
    const group = rtf.slice(found.index, end);
    // Word has one that floats a second time, as if it stood in the line.
    if (found[1] === "pict" && !group.includes("fPseudoInline")) {
      pictures.push(pictureOf(group));
    }
    PICTURE.lastIndex = end;
  }
  return pictures;
}
