/**
 * The font of formulas. A browser draws a root or a bracket as tall as what it
 * holds only with a font that has mathematics tables, and a device may have
 * none, as a phone with Android.
 */

/** The font family that the part `formula` draws formulas in. */
const FAMILY = "Provatia Formulas";

/**
 * The fonts with mathematics tables that devices bring, by the full name and
 * the PostScript name of each, since browsers differ in which they look for
 * (CSS Fonts Module Level 4, section 4.3.3): of macOS and iOS, of Windows, and
 * of Linux.
 */
const DEVICE_FONTS = [
  "STIX Two Math",
  "STIXTwoMath",
  "STIXTwoMath-Regular",
  "Cambria Math",
  "CambriaMath",
  "Latin Modern Math",
  "LatinModernMath-Regular",
  "Noto Sans Math",
  "NotoSansMath-Regular",
];

/** Whether the browser takes `source` as the font of formulas of the page. */
async function takes(source: string | BufferSource): Promise<boolean> {
  try {
    document.fonts.add(await new FontFace(FAMILY, source).load());
    return true;
  } catch {
    // The device has no such font, or the browser takes none from a page.
    return false;
  }
}

/** Adds the font to a page that does not have it. */
async function addFormulaFont(deviceFonts: readonly string[]): Promise<void> {
  // A browser may give the family back in quotes.
  if ([...document.fonts].some(({ family }) => family.includes(FAMILY))) {
    return;
  }
  const names = deviceFonts.map((name) => `local("${name}")`).join(", ");
  if (names !== "" && (await takes(names))) {
    return;
  }
  const { FORMULA_FONT } = await import("./built-formula-font.js");
  await takes(
    Uint8Array.from(atob(FORMULA_FONT), (byte) => byte.charCodeAt(0)),
  );
}

/** The load under way, which whoever asks meanwhile shares. */
let loading: Promise<void> | undefined;

/**
 * Gives the page the font of formulas: the first of `deviceFonts` that the
 * device has, or else the one of this package, whose code loads then alone.
 * A browser that takes no font from a page draws formulas with its own. A page
 * that has the font already is left as it is.
 *
 * @throws When the code of the font does not load.
 *
 * @example
 * ```ts
 * import { loadFormulaFont } from "@provatia/tokens/formula-font";
 *
 * // Before the page shows its first formula.
 * await loadFormulaFont();
 * ```
 */
export function loadFormulaFont(
  deviceFonts: readonly string[] = DEVICE_FONTS,
): Promise<void> {
  loading ??= addFormulaFont(deviceFonts).finally(() => {
    loading = undefined;
  });
  return loading;
}
