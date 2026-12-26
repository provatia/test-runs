/**
 * `parts`, what the `mfenced` `source` holds, between its fences and with its
 * separators, each made by `sign`: the expanded form that MathML 3, section
 * 3.3.8, gives the element, which MathML Core leaves out and browsers no longer
 * draw (https://www.w3.org/TR/MathML3/chapter3.html#presm.mfenced).
 */
export function fenced<Part>(
  source: Element,
  parts: readonly Part[],
  sign: (text: string, role: "fence" | "separator") => Part,
): Part[] {
  const separators = Array.from(
    (source.getAttribute("separators") ?? ",").replaceAll(/\s/g, ""),
  );
  const separated = parts.flatMap((part, index) => {
    const separator = separators[index - 1] ?? separators.at(-1);
    return index === 0 || separator === undefined
      ? [part]
      : [sign(separator, "separator"), part];
  });
  return [
    sign(source.getAttribute("open") ?? "(", "fence"),
    ...separated,
    sign(source.getAttribute("close") ?? ")", "fence"),
  ];
}
