import { type ActiveSupports, elementOf } from "./active-supports.js";

/**
 * `element` of a PNP document as an object of its attributes and of its
 * children by name, a name that recurs as a list of its values; an element of
 * text alone as its text, and one of nothing, or none, as an empty object. The
 * PNP XSD gives no element of a support both attributes and text.
 */
function assignedValue(element: Element | undefined): unknown {
  const value: Record<string, unknown> = {};
  for (const { name, value: given } of element?.attributes ?? []) {
    value[name] = given;
  }
  for (const child of element?.children ?? []) {
    const given = assignedValue(child);
    const earlier = value[child.localName];
    value[child.localName] =
      earlier === undefined ? given : [earlier, given].flat();
  }
  const text = element?.textContent.trim() ?? "";
  return text === "" || Object.keys(value).length > 0 ? value : text;
}

/**
 * The supports turned on, as the members of an `access-for-all-pnp` that a
 * portable custom interaction's `setRenderingProperties` is given: each by the
 * name of its element, with the settings that apply.
 */
export function activeMembers(
  supports: ActiveSupports,
): Readonly<Record<string, unknown>> {
  return Object.fromEntries(
    [...supports.names].map((name) => [
      name,
      assignedValue(elementOf(supports, name)),
    ]),
  );
}
