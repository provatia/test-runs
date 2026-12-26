/**
 * LaTeX as the MathML of a text. MathLive, in which a formula is written,
 * converts it as well, and gives `\frac{l}{g}` three children, which no
 * `mfrac` may have, and `\overline{AB}` none.
 */
import temml from "temml";

import { onlyPresenting, unreadFormula } from "./mathml.ts";

/** What MathLive writes for the letters that it knows a meaning of. */
const MACROS = {
  "\\differentialD": "d",
  "\\exponentialE": "e",
  "\\imaginaryI": "i",
  "\\imaginaryJ": "j",
};

/**
 * The MathML of `latex` with it in an annotation, an empty text for an empty
 * formula, and {@link unreadFormula} for one that cannot be read.
 */
export function mathmlOf(latex: string): string {
  if (latex.trim() === "") {
    return "";
  }
  const holder = document.createElement("div");
  try {
    temml.render(latex, holder, {
      annotate: true,
      macros: { ...MACROS },
      throwOnError: true,
    });
  } catch (error) {
    if (error instanceof Error && error.name === "ParseError") {
      return unreadFormula(latex);
    }
    throw error;
  }
  const formula = holder.firstElementChild;
  if (formula === null) {
    return unreadFormula(latex);
  }
  // The classes are of a style sheet of Temml's that no candidate loads.
  for (const styled of [formula, ...formula.querySelectorAll("[class]")]) {
    styled.removeAttribute("class");
  }
  onlyPresenting(formula);
  return new XMLSerializer().serializeToString(formula);
}
