/**
 * The accessibility tree Chromium builds of the page, read through the
 * Chrome DevTools Protocol: the semantics a component gives itself through
 * `ElementInternals`, and relations to elements of other trees, reach that
 * tree alone, since a page cannot read them back.
 */
import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";

/** A node of the accessibility tree, as the protocol reports it. */
interface ProtocolNode {
  readonly ignored: boolean;
  readonly role?: { readonly value: string };
  readonly name?: { readonly value: string };
  readonly description?: { readonly value: string };
}

/** The frames of the page, as the protocol reports them. */
interface FrameTree {
  readonly frame: { readonly id: string };
  readonly childFrames?: readonly FrameTree[];
}

/** A node of the accessibility tree that assistive technology is given. */
export interface AccessibleNode {
  readonly role: string;
  readonly name: string;
  readonly description: string;
}

/** The ids of `tree`'s frame and of every frame inside it. */
function frameIds(tree: FrameTree): string[] {
  return [tree.frame.id, ...(tree.childFrames ?? []).flatMap(frameIds)];
}

/**
 * The nodes of the accessibility tree that are not ignored, of the page and
 * of the frame the tests run in.
 */
export async function accessibleNodes(): Promise<AccessibleNode[]> {
  const session = chromiumProtocol();
  const { frameTree } = (await session.send("Page.getFrameTree")) as {
    frameTree: FrameTree;
  };
  const trees = await Promise.all(
    frameIds(frameTree).map(
      async (frameId) =>
        (await session.send("Accessibility.getFullAXTree", { frameId })) as {
          nodes: readonly ProtocolNode[];
        },
    ),
  );
  return trees
    .flatMap(({ nodes }) => nodes)
    .filter((node) => !node.ignored)
    .map((node) => ({
      role: node.role?.value ?? "",
      name: node.name?.value ?? "",
      description: node.description?.value ?? "",
    }));
}

/**
 * The `aria-readonly` the built-in component `component` gives its host
 * through `ElementInternals`, read from its `internals`: a page cannot
 * read the semantics of `ElementInternals` back, and the tree the protocol
 * reports carries the read-only state of a text box but not of a radio
 * group.
 */
export function hostReadOnly(component: Element): string | null {
  return (component as unknown as { internals: ElementInternals }).internals
    .ariaReadOnly;
}

/**
 * The labels `element` names by `aria-labelledby` in its own tree, each
 * as its trimmed text and its language, which a component gives a label
 * of its locale so that the label is read in the locale's language;
 * throws for an id its tree does not hold, a reference broken across a
 * shadow boundary.
 */
export function labelsOf(
  element: Element,
): { readonly text: string; readonly language: string }[] {
  const tree = element.getRootNode() as Document | ShadowRoot;
  return (element.getAttribute("aria-labelledby") ?? "")
    .split(/\s+/)
    .filter((id) => id !== "")
    .map((id) => {
      const label = tree.getElementById(id);
      if (label === null) {
        throw new Error(`the label ${id} is not in the element's tree`);
      }
      return label;
    })
    .map((label) => ({
      text: label.textContent.trim(),
      language: label.closest("[lang]")?.getAttribute("lang") ?? "",
    }));
}
