import { MATHML_NAMESPACE } from "../content/content-document.js";
import {
  formulaOnOneLine,
  type ScriptKind,
  scriptOnOneLine,
} from "../content/formula-on-one-line.js";
import { withBracketedAnnotations } from "../content/html-subset.js";

/** How text gives a formula, and a script of the kind `kind` after `before`. */
export interface Writing {
  readonly formula: (formula: Element) => string;
  readonly script: (kind: ScriptKind, text: string, before: string) => string;
}

/** The writing of a line that is shown. */
export const ON_ONE_LINE: Writing = {
  formula: formulaOnOneLine,
  script: scriptOnOneLine,
};

/** The elements that break a line, or stand on lines of their own. */
const LINES =
  /^(?:address|article|aside|blockquote|br|caption|d[dlt]|div|fig(?:caption|ure)|h[1-6r]|header|footer|li|nav|[ou]l|p|pre|section|summary|t[dhr])$/;

/** The text that stands for `node`, which follows `before`, in `writing`. */
function textOf(node: Node, writing: Writing, before = ""): string {
  if (!(node instanceof Element)) {
    return node instanceof Text ? node.data : "";
  }
  if (node.localName === "img") {
    return ` ${node.getAttribute("alt") ?? ""} `;
  }
  if (node.namespaceURI === MATHML_NAMESPACE) {
    return writing.formula(node);
  }
  let text = "";
  for (const child of node.childNodes) {
    text += textOf(child, writing, before + text);
  }
  if (node.localName === "sup" || node.localName === "sub") {
    return writing.script(node.localName, text, before);
  }
  return LINES.test(node.localName) ? ` ${text} ` : text;
}

/**
 * The text that stands for `element`, a QTI element of content, where only
 * text can show it, as in an option of a list: its text, with each image
 * given by its alternative text, an `img` by its `alt` and an `object` by
 * its fallback content, each formula and each script in `writing`, each
 * annotation of a ruby in brackets, those of its `rp` where it has any, and
 * each run of whitespace read as one space.
 */
export function textAlternativeOf(
  element: Element,
  writing = ON_ONE_LINE,
): string {
  return textOf(withBracketedAnnotations(element), writing)
    .replaceAll(/\s+/g, " ")
    .trim();
}

/**
 * The name of `choice` where only text can give it: its `object-label`, its
 * text alternative, or, where it has neither, its identifier.
 */
export function choiceName(choice: Element): string {
  return (
    choice.getAttribute("object-label") ??
    (textAlternativeOf(choice) || (choice.getAttribute("identifier") ?? ""))
  );
}
