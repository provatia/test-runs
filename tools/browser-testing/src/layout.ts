/**
 * What of a page a person cannot read or press as it is laid out: found in the
 * page by `layoutFindings`, and asked of it at two sizes of its text by
 * `layoutFailures`.
 */
import type { Page } from "@playwright/test";

/**
 * That the page is wider than its window; each text of it, through every
 * shadow root and one that a style writes too, that is cut short, but for the
 * summary of what opens, which holds the whole; and each two texts or controls
 * that lie over one another, so that one hides the other or takes its press.
 * What is raised over the page, such as a dialog, a menu, or a bar that stays
 * in place as the page scrolls, is compared with what stands in it alone.
 *
 * It runs in the page, passed to `page.evaluate`, and so uses nothing from
 * outside its own body.
 */
export function layoutFindings(): string[] {
  /** The pixels by which edges that touch may differ in rounding. */
  const ROUNDING = 1;
  /** The part of a line's height that its letters leave empty at each edge. */
  const LEADING = 0.2;
  const CONTROL =
    "a[href], button, input, select, summary, textarea, [contenteditable='true'], [role='button']";
  const TRANSPARENT = "rgba(0, 0, 0, 0)";
  /** What a text holds that is read: dashes drawn under a field are none. */
  const READ = /[\p{Letter}\p{Number}]/u;

  /** The left, top, right, and bottom edge of what is seen of a line. */
  type Box = readonly [number, number, number, number];
  /** What the page shows: a text, or a control. */
  interface Shown {
    readonly name: string;
    /** The control, or for a text nothing. */
    readonly control: Element | undefined;
    /** It and what holds it as the page is laid out, the nearest first. */
    readonly chain: readonly Element[];
    /** The nearest of them that is raised over the page. */
    readonly layer: Element | undefined;
    /** Where each of its lines is seen. */
    readonly boxes: readonly Box[];
    /** Whether it draws them, as a control without an edge does not. */
    readonly isDrawn: boolean;
  }

  const chainOf = (node: Element | Text): Element[] => {
    const root = node.getRootNode();
    const holder =
      node.assignedSlot ??
      node.parentElement ??
      (root instanceof ShadowRoot ? root.host : null);
    return [
      ...(node instanceof Element ? [node] : []),
      ...(holder === null ? [] : chainOf(holder)),
    ];
  };
  const hasEdge = (style: CSSStyleDeclaration): boolean =>
    style.backgroundColor !== TRANSPARENT ||
    (style.borderBlockEndWidth !== "0px" &&
      style.borderBlockEndColor !== TRANSPARENT);
  const found = new Set<string>();
  const shown: Shown[] = [];
  const { clientWidth, scrollWidth } = document.documentElement;
  if (scrollWidth > clientWidth) {
    found.add(
      `the page is ${String(scrollWidth)} pixels wide in ${String(clientWidth)}`,
    );
  }

  const add = (node: Element | Text, name: string, rects: DOMRectList) => {
    const control = node instanceof Element ? node : undefined;
    const chain = chainOf(node).map((element) => ({
      element,
      style: getComputedStyle(element),
    }));
    // An element without a box of its own does not say whether it is seen.
    const boxed = chain.find(({ style }) => style.display !== "contents");
    const isSeen =
      boxed?.element.checkVisibility({
        opacityProperty: true,
        visibilityProperty: true,
      }) === true &&
      // What is clipped by itself is there for a screen reader alone.
      chain.every(
        ({ style }) =>
          style.clipPath === "none" &&
          style.getPropertyValue("clip") === "auto",
      );
    if (!isSeen) {
      return;
    }
    const clipping = chain.filter(
      ({ element, style }) =>
        element !== control &&
        !element.matches("summary") &&
        !element.contains(document.body) &&
        style.display !== "inline" &&
        style.overflowX !== "visible",
    );
    let isCut = false;
    const boxes: Box[] = [];
    for (const rect of rects) {
      let { left, top, right, bottom } = rect;
      for (const { element, style } of clipping) {
        const edge = element.getBoundingClientRect();
        left = Math.max(left, edge.left);
        top = Math.max(top, edge.top);
        right = Math.min(right, edge.right);
        bottom = Math.min(bottom, edge.bottom);
        // What scrolls can be scrolled to.
        isCut ||=
          (/hidden|clip/.test(style.overflowX) &&
            right - left < rect.width - ROUNDING) ||
          (/hidden|clip/.test(style.overflowY) &&
            bottom - top < rect.height * (1 - 2 * LEADING));
      }
      boxes.push([left, top, right, bottom]);
    }
    if (control === undefined && isCut) {
      found.add(`"${name}" is cut short`);
    }
    shown.push({
      name,
      control,
      chain: chain.map(({ element }) => element),
      layer: chain.find(
        ({ element, style }) =>
          element.matches("dialog, [popover]") ||
          /fixed|sticky/.test(style.position) ||
          style.zIndex !== "auto",
      )?.element,
      boxes,
      isDrawn: control === undefined || hasEdge(getComputedStyle(control)),
    });
  };

  /** Each takes back a change that the search made to the page. */
  const undo: (() => void)[] = [];
  const unwritten = new CSSStyleSheet();
  unwritten.replaceSync(
    "[data-written~='before']::before, [data-written~='after']::after { content: none !important; }",
  );
  /**
   * Puts an element in place of each text that a style writes before or after
   * the children of `element`, as no script is told where such a text stands.
   * One that a counter writes is not read out to a script, and is left.
   */
  const writeOut = (element: Element) => {
    for (const place of ["before", "after"] as const) {
      const style = getComputedStyle(element, `::${place}`);
      const [, text = ""] = /^"((?:[^"\\]|\\.)*)"/.exec(style.content) ?? [];
      if (READ.test(text)) {
        const written = document.createElement("span");
        written.textContent = text;
        for (const property of style) {
          written.style.setProperty(property, style.getPropertyValue(property));
        }
        element.setAttribute(
          "data-written",
          `${element.getAttribute("data-written") ?? ""} ${place}`,
        );
        element[place === "before" ? "prepend" : "append"](written);
        undo.push(() => {
          written.remove();
          element.removeAttribute("data-written");
        });
      }
    }
  };

  const visit = (scope: HTMLElement | ShadowRoot) => {
    const { adoptedStyleSheets } = scope.getRootNode() as Document | ShadowRoot;
    adoptedStyleSheets.push(unwritten);
    undo.push(() => adoptedStyleSheets.pop());
    const nodes = document.createTreeWalker(
      scope,
      NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
    );
    for (let node = nodes.nextNode(); node !== null; node = nodes.nextNode()) {
      if (node instanceof Text) {
        if (READ.test(node.data)) {
          const range = document.createRange();
          range.selectNodeContents(node);
          add(node, node.data.trim(), range.getClientRects());
        }
      } else if (node instanceof Element) {
        if (node.matches(CONTROL)) {
          const name = node.ariaLabel ?? node.textContent.trim();
          add(node, name || node.localName, node.getClientRects());
        }
        writeOut(node);
        if (node.shadowRoot !== null) {
          visit(node.shadowRoot);
        }
      }
    }
  };
  visit(document.body);
  for (const takeBack of undo) {
    takeBack();
  }

  /** What of `box`, a line of `one`, its letters or its control leave empty. */
  const emptyOf = (one: Shown, [, top, , bottom]: Box): number =>
    one.control === undefined ? LEADING * (bottom - top) : 0;
  const doMeet = (one: Shown, other: Shown): boolean =>
    one.boxes.some((box) =>
      other.boxes.some(
        (against) =>
          Math.min(box[2], against[2]) - Math.max(box[0], against[0]) >
            ROUNDING &&
          Math.min(box[3], against[3]) - Math.max(box[1], against[1]) >
            ROUNDING + emptyOf(one, box) + emptyOf(other, against),
      ),
    );
  /**
   * Whether one may hide the other or take its press. The words of a control
   * without an edge are a text of their own, and what is empty around them
   * hides no other.
   */
  const doHinder = (one: Shown, other: Shown): boolean =>
    (one.isDrawn && other.isDrawn) ||
    (one.control !== undefined && other.control !== undefined);
  /** Whether one of them holds the other, or a label holds both. */
  const belong = (one: Shown, other: Shown): boolean =>
    one.chain.some(
      (element) =>
        (element === one.control ||
          element === other.control ||
          element.localName === "label") &&
        other.chain.includes(element),
    );
  shown.forEach((one, index) => {
    for (const other of shown.slice(index + 1)) {
      if (
        one.layer === other.layer &&
        doHinder(one, other) &&
        doMeet(one, other) &&
        !belong(one, other)
      ) {
        found.add(`"${one.name}" and "${other.name}" lie over one another`);
      }
    }
  });
  return [...found];
}

/**
 * What of the layout of `page` fails a test: its {@link layoutFindings}, with
 * its text as it is and enlarged to 200%.
 */
export async function layoutFailures(page: Page): Promise<string[]> {
  const enlarge = (fontSize: string) =>
    page.evaluate(async (size) => {
      document.documentElement.style.fontSize = size;
      // An observer tells the first size of what it is given after every
      // other has told what changed, and a component may look at its size a
      // frame later.
      await new Promise((told) => {
        new ResizeObserver(() =>
          requestAnimationFrame(() => requestAnimationFrame(told)),
        ).observe(document.documentElement);
      });
    }, fontSize);
  const found = await page.evaluate(layoutFindings);
  await enlarge("200%");
  const enlarged = await page.evaluate(layoutFindings);
  await enlarge("");
  return [...found, ...enlarged.map((each) => `with text at 200%, ${each}`)];
}
