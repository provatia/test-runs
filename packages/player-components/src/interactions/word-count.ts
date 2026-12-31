/** How many words `text` has: runs of what is no space and no line break. */
export function wordsIn(text: string): number {
  return text.split(/\s+/u).filter((word) => word !== "").length;
}
