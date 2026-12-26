/**
 * Whether the attribute `name` of `element`, of the XML Schema type
 * `xs:boolean`, is true: its value is `true` or `1` once the whitespace
 * the type collapses is removed (XML Schema 1.1 Part 2, section 3.3.2).
 * An absent attribute, `false`, `0`, and any other value are false.
 */
export function booleanAttribute(element: Element, name: string): boolean {
  const value = element.getAttribute(name)?.trim();
  return value === "true" || value === "1";
}
