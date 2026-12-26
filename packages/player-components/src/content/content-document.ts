import { InvalidItemMarkupError } from "../errors.js";

/** The namespace of QTI 3 content. */
export const QTI_NAMESPACE = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/** The namespace of MathML, which QTI 3 content embeds as `m3:math`. */
export const MATHML_NAMESPACE = "http://www.w3.org/1998/Math/MathML";

/**
 * The root element of the QTI document `markup`, which must be a `name`
 * element of the QTI namespace; throws an {@link InvalidItemMarkupError}
 * that names the document as `what` for any other markup.
 */
export function qtiElement(
  markup: string,
  name: string,
  what: string,
): Element {
  const parsed = new DOMParser().parseFromString(markup, "application/xml");
  // A parser that finds the XML not well formed reports it in a
  // `parsererror` element of its own namespace, not as an exception.
  const parseError = parsed.getElementsByTagName("parsererror")[0];
  if (parseError !== undefined) {
    throw new InvalidItemMarkupError(
      `${what} is not well-formed XML: ${parseError.textContent.trim()}`,
    );
  }
  const root = parsed.documentElement;
  if (root.namespaceURI !== QTI_NAMESPACE || root.localName !== name) {
    throw new InvalidItemMarkupError(`${what} is not a ${name} document`);
  }
  return root;
}

/** The children of `element` whose local name is `name`. */
export function childrenNamed(element: Element, name: string): Element[] {
  return [...element.children].filter((child) => child.localName === name);
}
