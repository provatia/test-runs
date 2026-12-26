/**
 * `text`, one long word such as an access code, in groups of 4 characters,
 * which are read and typed with fewer slips.
 */
export function grouped(text: string): string {
  return text.replace(/.{4}(?=.)/g, "$& ");
}
