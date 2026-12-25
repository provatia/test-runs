/** Finding what components show, and where the focus is, through their shadow roots. */
import { expect } from "vitest";

/**
 * The first element in `node`, its shadow root included, that matches
 * `selector`, looking into the shadow root of every element on the way.
 */
export function findThroughShadowRoots(
  node: Element | ShadowRoot,
  selector: string,
): HTMLElement | undefined {
  const scopes: ParentNode[] =
    node instanceof Element && node.shadowRoot !== null
      ? [node.shadowRoot, node]
      : [node];
  for (const scope of scopes) {
    const found = scope.querySelector<HTMLElement>(selector);
    if (found !== null) {
      return found;
    }
    for (const element of scope.querySelectorAll("*")) {
      const inner =
        element.shadowRoot === null
          ? undefined
          : findThroughShadowRoots(element.shadowRoot, selector);
      if (inner !== undefined) {
        return inner;
      }
    }
  }
  return undefined;
}

/**
 * Every element in `scope` and in the shadow roots under it that matches
 * `selector`, in document order within each tree.
 */
export function allThroughShadowRoots(
  scope: ParentNode,
  selector: string,
): Element[] {
  return [...scope.querySelectorAll("*")].flatMap((element) => [
    ...(element.matches(selector) ? [element] : []),
    ...(element.shadowRoot === null
      ? []
      : allThroughShadowRoots(element.shadowRoot, selector)),
  ]);
}

/** The element matching `selector` in `node`, once it is shown. */
export async function whenShown(
  node: Element,
  selector: string,
): Promise<HTMLElement> {
  await expect.poll(() => findThroughShadowRoots(node, selector)).toBeDefined();
  const element = findThroughShadowRoots(node, selector);
  if (element === undefined) {
    throw new Error(`${selector} is not shown`);
  }
  return element;
}

/** The element that has the focus, looking into shadow roots. */
export function focusedElement(): Element | null {
  let element = document.activeElement;
  while (element?.shadowRoot?.activeElement != null) {
    element = element.shadowRoot.activeElement;
  }
  return element;
}
