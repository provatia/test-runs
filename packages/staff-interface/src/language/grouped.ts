/** One long word in groups, which are read and typed with fewer slips. */

/** The characters shown together. */
const GROUP_LENGTH = 4;

/** `text` in groups of 4 characters, joined by `separator`. */
export function grouped(text: string, separator: string): string {
  return (
    text
      .match(new RegExp(`.{1,${String(GROUP_LENGTH)}}`, "g"))
      ?.join(separator) ?? text
  );
}
