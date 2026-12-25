import { copyLanguage, copySupportAttributes } from "../content/html-subset.js";

/**
 * The role and states that a component sets on the control showing a
 * choice from what the candidate does, which content does not override.
 */
export const CHOICE_STATES: ReadonlySet<string> = new Set([
  "role",
  "aria-checked",
  "aria-disabled",
  "aria-pressed",
  "aria-selected",
]);

/**
 * The states that a component sets on the checkbox or radio button of a
 * choice the candidate selects: those of {@link CHOICE_STATES}, and
 * whether the interaction is read-only.
 */
export const SELECTION_STATES: ReadonlySet<string> = new Set([
  ...CHOICE_STATES,
  "aria-readonly",
]);

/**
 * The role a component gives a field it shows, a list, a text box, or a
 * range, whether it is read-only, and its descriptions and validity, to
 * which the messages of the constraints belong, which the component sets
 * from content's attributes, the interaction's, and its own state.
 */
export const FIELD_STATES: ReadonlySet<string> = new Set([
  "role",
  "aria-describedby",
  "aria-invalid",
  "aria-readonly",
]);

/**
 * The WAI-ARIA attributes whose value lists ID references, each with the
 * property that gives the elements it names. A control in a component's
 * shadow root cannot name by ID an element of the item's content, which is
 * in another tree, but it can be given the element; `aria-activedescendant`,
 * a single reference, is given by `ariaActiveDescendantElement`.
 */
const ELEMENT_REFERENCES = {
  "aria-controls": "ariaControlsElements",
  "aria-describedby": "ariaDescribedByElements",
  "aria-details": "ariaDetailsElements",
  "aria-errormessage": "ariaErrorMessageElements",
  "aria-flowto": "ariaFlowToElements",
  "aria-labelledby": "ariaLabelledByElements",
} as const;

/** Whether `name` is a WAI-ARIA attribute of a list of ID references. */
function isElementReference(
  name: string,
): name is keyof typeof ELEMENT_REFERENCES {
  return Object.hasOwn(ELEMENT_REFERENCES, name);
}

/**
 * The elements the ID references of the attribute `name` of `source` name,
 * resolved in the tree of `host`, the component, where the item's content
 * is; none where `source` does not carry it.
 */
export function referencedElements(
  source: Element,
  name: keyof typeof ELEMENT_REFERENCES,
  host: Element,
): Element[] {
  const tree = host.getRootNode() as Document | ShadowRoot;
  return (source.getAttribute(name) ?? "")
    .split(/\s+/)
    .filter((reference) => reference !== "")
    .map((reference) => tree.getElementById(reference))
    .filter((element) => element !== null);
}

/**
 * Gives `control`, an element of a component's shadow root that shows the
 * QTI element `source` of an interaction, the role and ARIA attributes
 * `source` declares, but those named in `managed`, which the component
 * sets itself, and `aria-owns`: owning an element of content would move it
 * into the control, and the host, in content's tree, carries it. Each ID
 * reference is resolved in the tree of `host`, the component, where the
 * item's content is, and given to `control` as the element it names.
 */
export function exposeAria(
  source: Element,
  control: Element,
  host: Element,
  managed: ReadonlySet<string> = new Set(),
): void {
  const tree = host.getRootNode() as Document | ShadowRoot;
  for (const { name, value } of source.attributes) {
    if (
      (name !== "role" && !name.startsWith("aria-")) ||
      name === "aria-owns" ||
      managed.has(name)
    ) {
      continue;
    }
    if (name === "aria-activedescendant") {
      control.ariaActiveDescendantElement = tree.getElementById(value);
    } else if (isElementReference(name)) {
      control[ELEMENT_REFERENCES[name]] = referencedElements(
        source,
        name,
        host,
      );
    } else {
      control.setAttribute(name, value);
    }
  }
}

/**
 * Gives `control`, the element of a component's shadow root that shows the
 * QTI element `source` of an interaction, such as a hotspot, the `id`,
 * language, and direction `source` declares, the attributes that concern
 * the supports, and its role and ARIA attributes as {@link exposeAria}
 * gives them, but those named in `managed`, by default
 * {@link CHOICE_STATES}.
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
