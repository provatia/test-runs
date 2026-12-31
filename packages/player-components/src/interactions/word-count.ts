/** The words of `text`: what stands between spaces and line breaks. */
export function wordsIn(text: string): number {
  return text.split(/\s+/u).filter((word) => word !== "").length;
}
