/** The numeral of `place` that counts a, b, …, z, aa, ab, and so on. */
function letters(place: number): string {
  return place === 0
    ? ""
    : letters(Math.floor((place - 1) / 26)) +
        String.fromCharCode(97 + ((place - 1) % 26));
}

/** The Chinese numeral of `place`, up to the 99 that no interaction reaches. */
function ideographs(place: number): string {
  const digit = (of: number) => "一二三四五六七八九".charAt(of - 1);
  const tens = Math.floor(place / 10);
  return (
    (tens > 1 ? digit(tens) : "") + (tens > 0 ? "十" : "") + digit(place % 10)
  );
}

/**
 * What stands before the choice of `interaction` at `place`, counted from 1,
 * by the QTI 3 shared vocabulary's sections 1.2.1.1 to 1.2.1.3 and 1.2.9.1 to
 * 1.2.9.2: the numeral that its class `qti-labels-…` asks for, with the suffix
 * of its class `qti-labels-suffix-…`, a full stop without one; nothing where no
 * class asks for a numeral. It is text, since Chromium gives a name the suffix
 * of a counter of CSS and not its numeral.
 */
export function labelOf(
  { classList }: Element,
  place: number,
): string | undefined {
  const asksFor = (what: string) => classList.contains(`qti-labels-${what}`);
  const numeral = asksFor("cjk-ideographic")
    ? ideographs(place)
    : asksFor("upper-alpha")
      ? letters(place).toUpperCase()
      : asksFor("lower-alpha")
        ? letters(place)
        : asksFor("decimal")
          ? String(place)
          : undefined;
  return (
    numeral &&
    numeral +
      (asksFor("suffix-none") ? "" : asksFor("suffix-parenthesis") ? ")" : ".")
  );
}
