/**
 * The symbols of an access code and of the number of a score report, which
 * are printed, shown, and typed in groups of four.
 */

/** How many symbols an access code has. */
export const CODE_SYMBOLS = 12;

/** The symbols of `typed`, without the spaces and hyphens that group them. */
export function symbolsOf(typed: string): string {
  return typed.replace(/[^0-9a-z]/gi, "").toUpperCase();
}

/**
 * `symbols` in the groups of four in which an access code and the number of
 * a score report are printed.
 */
export function grouped(symbols: string): string {
  return symbols.replace(/.{4}(?=.)/g, "$& ");
}
