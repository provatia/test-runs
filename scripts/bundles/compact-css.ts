/**
 * The rules of the stylesheet `css`, or of a part of one, without its comments
 * and the layout of its source: spaces stay where they part two words.
 */
export function compactCss(css: string): string {
  return css
    .replaceAll(/\/\*[\s\S]*?\*\//g, "")
    .replaceAll(/\s+/g, " ")
    .replaceAll(
      /("[^"]*"|'[^']*')| ?([{};,]) ?|(?<=:) /g,
      (_, text?: string, mark?: string) => text ?? mark ?? "",
    );
}
