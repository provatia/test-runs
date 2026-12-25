import { copyLanguage, copySupportAttributes } from "../content/html-subset.js";

/**
 * `content`, the rendering of part of an interaction's content, in an
 * element `tagName` assigned to the slot `name`. A component holds it as a
 * child of its own and shows it through that slot of its shadow root, so
 * that the content stays in the shadow root of the item's body, where the
 * item's stylesheets apply.
 */
export function slotted(
  tagName: "div" | "span",
  name: string,
  content: Node,
): HTMLElement {
  const element = document.createElement(tagName);
  element.slot = name;
  element.append(content);
  return element;
}

/**
 * An element `tagName`, assigned to the slot `cards`, in which the item
 * renderer presents the catalog cards of `choice`, a choice the component
 * shows as a control of its shadow root, such as a hotspot or an option of
 * a list, which cannot hold them: it refers to the catalog `choice` refers
 * to, in the language `choice` declares, and is a group named `name`, the
 * choice's name. Undefined for a choice that refers to no catalog.
 */
export function slottedCards(
  tagName: "div" | "span",
  choice: Element,
  name: string,
): HTMLElement | undefined {
  const catalog = choice.getAttribute("data-catalog-idref");
  if (catalog === null) {
    return undefined;
  }
  const element = slotted(tagName, "cards", document.createDocumentFragment());
  element.setAttribute("data-catalog-idref", catalog);
  element.role = "group";
  element.ariaLabel = name;
  copyLanguage(choice, element);
  return element;
}

/**
 * `content`, the rendering of the content of `source`, a QTI element of an
 * interaction such as a choice, slotted as {@link slotted} slots it, with
 * the classes, language, and direction `source` declares, and its `id`
 * and the attributes that concern the supports when `isFirst`: a
 * component that shows the same content more than once gives them to the
 * first element showing it alone. The role and ARIA
 * attributes of `source` go to the control the component shows the choice
 * in, which assistive technology reads.
 */
export function slottedContent(
  tagName: "div" | "span",
  name: string,
  content: Node,
  source: Element,
  isFirst = true,
): HTMLElement {
  const element = slotted(tagName, name, content);
  const classes = source.getAttribute("class");
  if (classes !== null) {
    element.className = classes;
  }
  if (isFirst) {
    const id = source.getAttribute("id");
    if (id !== null) {
      element.id = id;
    }
    copySupportAttributes(source, element);
  }
  copyLanguage(source, element);
  return element;
}
