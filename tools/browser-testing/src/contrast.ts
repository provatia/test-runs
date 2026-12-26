/** The contrast of two colours. */

/** The relative luminance (WCAG 2.2) of `color`, as `rgb()` writes it. */
function luminanceOf(color: string): number {
  const [red = 0, green = 0, blue = 0] = (color.match(/[\d.]+/g) ?? []).map(
    (digits) => {
      const channel = Number(digits) / 255;
      return channel <= 0.04045
        ? channel / 12.92
        : ((channel + 0.055) / 1.055) ** 2.4;
    },
  );
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/**
 * The contrast ratio (WCAG 2.2) of `one` and `other`, opaque colours as
 * `getComputedStyle` gives them: `rgb()` in the sRGB space.
 */
export function contrastOf(one: string, other: string): number {
  const [darker = 0, lighter = 0] = [one, other]
    .map(luminanceOf)
    .sort((a, b) => a - b);
  return (lighter + 0.05) / (darker + 0.05);
}
