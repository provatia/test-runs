/**
 * Texts as the platform holds and compares them, `specs/platform/api-conventions`
 * "One spelling of names", so that two that look alike are one.
 */

/** White space but control characters and the ideographic space, a letter wide. */
const SPACES = /[^\S\t-\r\u3000]+/g;

/** What stands at the end of a text and is not seen. */
const ENDS = /^[\s\p{Bidi_Control}]+|[\s\p{Bidi_Control}]+$/gu;

/**
 * A joiner behind a letter of a script without capitals, which it shapes, or
 * any other.
 */
const JOINERS =
  /([^\p{ASCII}\p{Lowercase}\p{Uppercase}\u0300-\u036f\u200c\u200d][\u200c\u200d]+)|[\u200c\u200d]/gu;

/** `text`, such as a name, a title, or a room, as a reader sees it. */
export function asSeen(text: string): string {
  return text
    .replaceAll(/[\u00ad\u200b\u2060-\u2065\u206a-\u206f\ufeff]/g, "")
    .replaceAll(JOINERS, (_, joined: string | undefined) => joined ?? "")
    .replaceAll(SPACES, " ")
    .replaceAll(ENDS, "")
    .normalize();
}

/**
 * `text`, such as a candidate's number, of nothing but what a reader sees,
 * with a plain space for every other.
 */
export function plain(text: string): string {
  return asSeen(
    text
      .replaceAll(/\p{Default_Ignorable_Code_Point}/gu, "")
      .replaceAll(/[^\S\t-\r]/g, " "),
  );
}
