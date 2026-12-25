/**
 * The rule of `specs/player/design-system` that every drag operation has an
 * equivalent without dragging, as functions that run in the page: each is
 * passed to `page.addInitScript` or `page.evaluate`, so it uses nothing
 * from outside its own body.
 */

/**
 * Records, on `window.dragCaptures`, each element that captures a pointer,
 * as a component does when a drag starts, without capturing it: the
 * pointers `dragFindings` presses are synthetic, which a browser does not
 * let an element capture.
 */
export function recordPointerCaptures(): void {
  const captures: Element[] = [];
  Object.assign(window, { dragCaptures: captures });
  Element.prototype.setPointerCapture = function (this: Element) {
    captures.push(this);
  };
}

/**
 * What in the page, and in every shadow root under it, drags without an
 * equivalent. The function presses each element with a synthetic touch,
 * and an element whose press makes an element capture the pointer starts
 * a drag. Such an element takes a touch as a drag, not as a scroll of the
 * page, so it or an element around it has the computed `touch-action`
 * `none`; and it, or the element around it that does, names the controls
 * that do without dragging what its drag does in `data-drag-equivalent`,
 * by their ids in its own tree, itself included where pressing it starts
 * the equivalent. An element of `touch-action` `none` names them too. Each
 * control named must exist and be in the order of sequential focus
 * navigation, so that the keyboard and a tap reach it; the screen rules
 * hold it to the size of a target.
 */
export function dragFindings(): string[] {
  const captures = (window as unknown as { dragCaptures: Element[] })
    .dragCaptures;
  const findings: string[] = [];
  const describe = (element: Element) =>
    `${element.localName}${element.id === "" ? "" : `#${element.id}`}${
      element.getAttribute("class") === null
        ? ""
        : `.${(element.getAttribute("class") ?? "").trim().split(/\s+/).join(".")}`
    }`;
  /** `element` and the elements around it, across slots and shadow roots. */
  const around = (element: Element): Element[] => {
    const chain: Element[] = [];
    for (let at: Node | null = element; at !== null;) {
      if (at instanceof Element) {
        chain.push(at);
      }
      at =
        (at instanceof Element ? at.assignedSlot : null) ??
        (at.parentNode instanceof ShadowRoot
          ? at.parentNode.host
          : at.parentNode);
    }
    return chain;
  };
  /** Checks the controls `element` names as its equivalents. */
  const checkEquivalents = (element: Element) => {
    const names = (element.getAttribute("data-drag-equivalent") ?? "")
      .split(/\s+/)
      .filter((name) => name !== "");
    if (names.length === 0) {
      findings.push(`${describe(element)} drags without an equivalent`);
      return;
    }
    const tree = element.getRootNode() as Document | ShadowRoot;
    for (const name of names) {
      // `getElementById` is typed to return HTML elements, but an SVG element
      // has an id too.
      const control: Element | null = tree.getElementById(name);
      if (control === null) {
        findings.push(
          `${describe(element)} names ${name}, which is not in its tree`,
        );
      } else if (
        !(control instanceof HTMLElement || control instanceof SVGElement) ||
        control.tabIndex < 0
      ) {
        findings.push(
          `${describe(element)} names ${describe(control)}, which the keyboard does not reach`,
        );
      }
    }
  };
  /** Whether a touch on `element` makes an element capture the pointer. */
  const startsDrag = (element: Element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    const captured = captures.length;
    element.dispatchEvent(
      new PointerEvent("pointerdown", {
        pointerId: 1,
        pointerType: "touch",
        isPrimary: true,
        clientX: left + width / 2,
        clientY: top + height / 2,
        bubbles: true,
        composed: true,
        cancelable: true,
      }),
    );
    const capturer = captures[captured];
    capturer?.dispatchEvent(
      new PointerEvent("pointercancel", {
        pointerId: 1,
        pointerType: "touch",
        bubbles: true,
        composed: true,
      }),
    );
    return capturer !== undefined;
  };
  const visit = (root: Document | ShadowRoot) => {
    for (const element of root.querySelectorAll("*")) {
      if (element.shadowRoot !== null) {
        visit(element.shadowRoot);
      }
      if (getComputedStyle(element).touchAction === "none") {
        checkEquivalents(element);
      } else if (startsDrag(element)) {
        const holder = around(element).find(
          (outer) => getComputedStyle(outer).touchAction === "none",
        );
        if (holder === undefined) {
          findings.push(
            `${describe(element)} starts a drag that a touch scrolls instead`,
          );
        }
      }
    }
  };
  visit(document);
  return findings;
}
