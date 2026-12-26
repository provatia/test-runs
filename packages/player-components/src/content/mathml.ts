export { loadFormulaFont } from "@provatia/tokens/formula-font";

import { drawn } from "./drawn-mathml.js";
import { heldFor } from "./response-values.js";

/**
 * The global attributes of MathML Core, section 2.1.3, and those its
 * section 2.1.7 reserves, `intent` and `arg`, that the page takes: those
 * that present the expression. `autofocus` and `tabindex`, which move the
 * focus, `style`, which escapes the item's stylesheets, `nonce`, `data-`
 * attributes, and the event handlers, which run script, are not copied.
 */
const GLOBAL_ATTRIBUTES = new Set([
  "arg",
  "class",
  "dir",
  "displaystyle",
  "id",
  "intent",
  "mathbackground",
  "mathcolor",
  "mathsize",
  "scriptlevel",
]);

/**
 * The attributes MathML Core gives each element beyond the global ones,
 * by element name, from its sections 2.1.1 and 3, and the `linebreak` of
 * MathML 3, by which `drawn` parts lines. The `href` of `a`, section 3.6, is not
 * copied, since a link opens a browsing context.
 */
const ELEMENT_ATTRIBUTES: Readonly<Record<string, ReadonlySet<string>>> = {
  annotation: new Set(["encoding"]),
  "annotation-xml": new Set(["encoding"]),
  maction: new Set(["actiontype", "selection"]),
  math: new Set(["alttext", "display"]),
  mfrac: new Set(["linethickness"]),
  mi: new Set(["mathvariant"]),
  mo: new Set([
    "fence",
    "form",
    "largeop",
    "lspace",
    "maxsize",
    "minsize",
    "movablelimits",
    "rspace",
    "separator",
    "stretchy",
    "symmetric",
  ]),
  mover: new Set(["accent"]),
  mpadded: new Set(["depth", "height", "lspace", "voffset", "width"]),
  mspace: new Set(["depth", "height", "linebreak", "width"]),
  mtd: new Set(["columnspan", "rowspan"]),
  munder: new Set(["accentunder"]),
  munderover: new Set(["accent", "accentunder"]),
};

/**
 * A MathML element of the page for the MathML element `source` of content,
 * holding `content`, its rendered content, and carrying the attributes of
 * MathML Core it allows, in no namespace, and `xml:lang` as `lang`.
 */
export function mathElement(
  source: Element,
  content: DocumentFragment,
): Element {
  const element = drawn(source, content);
  const allowed = heldFor(ELEMENT_ATTRIBUTES, source.localName);
  for (const attribute of source.attributes) {
    if (attribute.name === "xml:lang") {
      element.setAttribute("lang", attribute.value);
    } else if (
      attribute.namespaceURI === null &&
      (GLOBAL_ATTRIBUTES.has(attribute.name) ||
        allowed?.has(attribute.name) === true)
    ) {
      element.setAttribute(attribute.name, attribute.value);
    }
  }
  return element;
}
