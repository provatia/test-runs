import { MATHML_NAMESPACE } from "../content/content-document.js";
import {
  formulaOnOneLine,
  scriptOnOneLine,
} from "../content/formula-on-one-line.js";

/** The text that stands for `node`, which follows the character `before`. */
function textOf(node: Node, before = ""): string {
  if (!(node instanceof Element)) {
    return node instanceof Text ? node.data : "";
  }
  if (node.localName === "img") {
    return ` ${node.getAttribute("alt") ?? ""} `;
  }
  if (node.namespaceURI === MATHML_NAMESPACE) {
    return formulaOnOneLine(node);
  }
  let text = "";
  let last = before;
  for (const child of node.childNodes) {
    const next = textOf(child, last);
    text += next;
    last = next.at(-1) ?? last;
  }
  return node.localName === "sup" || node.localName === "sub"
    ? scriptOnOneLine(node.localName, text, before)
    : text;
}

/**
 * The text that stands for `element`, a QTI element of content, where only
 * text can show it, as in an option of a list: its text, with each image
 * given by its alternative text, an `img` by its `alt` and an `object` by
 * its fallback content, each formula and each script on one line, and each run
 * of whitespace read as one space.
 */
export function textAlternativeOf(element: Element): string {
  return textOf(element).replaceAll(/\s+/g, " ").trim();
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
