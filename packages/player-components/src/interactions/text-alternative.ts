import { MATHML_NAMESPACE } from "../content/content-document.js";
import { formulaOnOneLine } from "../content/formula-on-one-line.js";

/**
 * The text that stands for `element`, a QTI element of content, where only
 * text can show it, as in an option of a list: its text, with each image
 * given by its alternative text, an `img` by its `alt` and an `object` by
 * its fallback content, each formula on one line, and each run of whitespace
 * read as one space.
 */
export function textAlternativeOf(element: Element): string {
  const parts: string[] = [];
  const walk = (node: Node): void => {
    if (node.nodeType === Node.TEXT_NODE) {
      parts.push(node.textContent ?? "");
    } else if (node instanceof Element && node.localName === "img") {
      parts.push(` ${node.getAttribute("alt") ?? ""} `);
    } else if (
      node instanceof Element &&
      node.namespaceURI === MATHML_NAMESPACE
    ) {
      parts.push(formulaOnOneLine(node));
    } else {
      node.childNodes.forEach(walk);
    }
  };
  walk(element);
  return parts.join("").replaceAll(/\s+/g, " ").trim();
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
