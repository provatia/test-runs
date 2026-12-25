/** What the candidate selected, across the shadow roots that show the content. */
import type { RegionText } from "./marked-text.js";

/** Where `container` and `offset` fall in the text `region` holds. */
export function offsetIn(
  { runs }: RegionText,
  container: Node,
  offset: number,
): number {
  const run = runs.find(({ node }) => node === container);
  if (run !== undefined) {
    return run.start + offset;
  }
  const point = document.createRange();
  point.setStart(container, offset);
  let before = 0;
  for (const { node } of runs) {
    if (point.comparePoint(node, node.length) > 0) {
      break;
    }
    before += node.length;
  }
  return before;
}

/** The shadow roots inside `root`, at any depth, as of components. */
function innerRoots(root: ShadowRoot): ShadowRoot[] {
  return [...root.querySelectorAll("*")].flatMap((element) =>
    element.shadowRoot === null
      ? []
      : [element.shadowRoot, ...innerRoots(element.shadowRoot)],
  );
}

/**
 * The point of the tree of one of `roots` that the point `container` and
 * `offset` stands for: a point in a component's shadow root is the point
 * after the light nodes of the last slot before it, or else the start of
 * its host, as the component shows its content in its slots.
 */
function lightPoint(
  container: Node,
  offset: number,
  roots: readonly ShadowRoot[],
): [Node, number] {
  let point: [Node, number] = [container, offset];
  for (
    let root = container.getRootNode();
    root instanceof ShadowRoot && !roots.includes(root);
    root = point[0].getRootNode()
  ) {
    const at = document.createRange();
    at.setStart(...point);
    // The nodes assigned to a slot are its host's, in the tree around: a
    // slot's own content, shown where nothing is assigned, is not.
    const last = [...root.querySelectorAll("slot")]
      .filter((slot) => at.comparePoint(slot, 0) <= 0)
      .flatMap((slot) => slot.assignedNodes())
      .at(-1);
    point =
      last?.parentNode == null
        ? [root.host, 0]
        : [
            last.parentNode,
            [...last.parentNode.childNodes].indexOf(last as ChildNode) + 1,
          ];
  }
  return point;
}

/**
 * The range the candidate selected, its ends in the trees of `roots`:
 * read from `getComposedRanges`, given the options or, before them, the
 * shadow roots in turn, else from the selection of a shadow root, which
 * Chromium alone gives, else the document's own (MDN,
 * `Selection.getComposedRanges()` and `ShadowRoot.getSelection()`).
 */
export function selectedRange(
  roots: readonly ShadowRoot[],
): { start: [Node, number]; end: [Node, number] } | undefined {
  const selection = document.getSelection();
  if (selection === null || selection.rangeCount === 0) {
    return undefined;
  }
  const shadowRoots = [...roots, ...roots.flatMap(innerRoots)];
  // Not every browser served has it.
  const composed = selection as unknown as {
    getComposedRanges?: (...options: unknown[]) => StaticRange[];
  };
  let range: AbstractRange | undefined;
  if (composed.getComposedRanges !== undefined) {
    try {
      range = composed.getComposedRanges({ shadowRoots })[0];
    } catch {
      range = composed.getComposedRanges(...shadowRoots)[0];
    }
  } else {
    range = shadowRoots
      .map((root) =>
        (
          root as ShadowRoot & { getSelection?: () => Selection | null }
        ).getSelection?.(),
      )
      .find((own) => own != null && own.rangeCount > 0)
      ?.getRangeAt(0);
    range ??= selection.getRangeAt(0);
  }
  return range === undefined || range.collapsed
    ? undefined
    : {
        start: lightPoint(range.startContainer, range.startOffset, roots),
        end: lightPoint(range.endContainer, range.endOffset, roots),
      };
}
