/**
 * A formula as a text holds it: MathML, which candidates are shown, with the
 * LaTeX it was written as in an annotation, by which it is opened again.
 */
import { loadFormulaFont } from "@provatia/tokens/formula-font";

import { markupOf } from "../words.ts";

/** The namespace of MathML. */
const MATHML = "http://www.w3.org/1998/Math/MathML";

/** The encoding of an annotation in LaTeX, as MathML 3 names it. */
const LATEX = "application/x-tex";

/** The element that `markup` of a formula states. */
function formulaElement(markup: string): Element {
  return new DOMParser().parseFromString(markup, "application/xml")
    .documentElement;
}

/**
 * The formula `markup` to put on the page. Until the font of formulas has
 * loaded, or where it does not, the browser draws it in its own.
 */
export function drawnFormula(markup: string): Element {
  loadFormulaFont().catch(() => undefined);
  return document.importNode(formulaElement(markup), true);
}

/** The LaTeX that `markup` was written as, if it says so. */
export function latexOf(markup: string): string | undefined {
  return (
    formulaElement(markup).querySelector(`annotation[encoding="${LATEX}"]`)
      ?.textContent ?? undefined
  );
}

/**
 * The MathML that keeps `latex`, which no formula can be made of, as it is
 * written.
 */
export function unreadFormula(latex: string): string {
  const written = markupOf(latex);
  return `<math xmlns="${MATHML}"><semantics><merror><mtext>${written}</mtext></merror><annotation encoding="${LATEX}">${written}</annotation></semantics></math>`;
}

/**
 * Leaves of `formula`, pasted from another program, the MathML that only
 * presents: neither an element of another language, nor a link, a style, or
 * a script.
 */
export function onlyPresenting(formula: Element): void {
  for (const element of [formula, ...formula.querySelectorAll("*")]) {
    if (element.namespaceURI !== MATHML) {
      element.remove();
    }
    for (const { name } of [...element.attributes]) {
      if (/^on|href|^style$|^src$|^action/i.test(name)) {
        element.removeAttribute(name);
      }
    }
  }
}
