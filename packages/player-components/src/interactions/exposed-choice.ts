import { copyLanguage, copySupportAttributes } from "../content/html-subset.js";
import { CHOICE_STATES, exposeAria } from "./aria.js";
import { slotted } from "./slotted.js";

/**
 * Gives `control`, the element of a component's shadow root that shows the QTI
 * element `source` of an interaction, such as a hotspot, the `id`, language,
 * and direction `source` declares, the attributes that concern the supports,
 * and its role and ARIA attributes as {@link exposeAria} gives them, but those
 * named in `managed`, by default {@link CHOICE_STATES}.
 */
export function exposeChoice(
  source: Element,
  control: Element,
  host: Element,
  managed: ReadonlySet<string> = CHOICE_STATES,
): void {
  const id = source.getAttribute("id");
  if (id !== null) {
    control.id = id;
  }
  copyLanguage(source, control);
  exposeAria(source, control, host, managed);
  copySupportAttributes(source, control);
}

/**
 * The element `tagName`, assigned to the slot `cards`, in which the item
 * renderer presents the catalog cards of `choice`, which its control, such as
 * a hotspot or an option of a list, cannot hold: it refers to the catalog
 * `choice` refers to, in the language `choice` declares, and is a group named
 * `name`, the choice's name. None for a choice that refers to no catalog.
 */
export function slottedCards(
  tagName: "div" | "span",
  choice: Element,
  name: string,
): HTMLElement[] {
  const catalog = choice.getAttribute("data-catalog-idref");
  if (catalog === null) {
    return [];
  }
  const element = slotted(tagName, "cards", document.createDocumentFragment());
  element.setAttribute("data-catalog-idref", catalog);
  element.role = "group";
  element.ariaLabel = name;
  copyLanguage(choice, element);
  return [element];
}
