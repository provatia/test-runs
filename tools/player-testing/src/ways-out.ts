/**
 * The ways out of a page that its candidate could take, recorded as the page
 * renders them in any state: each link, form, and `target` attribute of its
 * document and of every shadow root in it, and each window it opens
 * (`specs/platform/safe-exam-browser` "No link out of the attempt"). The
 * frames of content, of opaque origins, are left out: their sandbox allows
 * no popup and no navigation of the page.
 */

/** A way out of a page: what offers it, and the address it leads to. */
export interface WayOut {
  readonly by: "link" | "form" | "target" | "window";
  /** The address, resolved against the page; the name, for a `target`. */
  readonly address: string;
}

/**
 * Records every way out the page offers from now on, in `provatiaWaysOut`
 * of the page and through its function `provatiaWayOut` where it has one.
 * It closes over nothing, so that Playwright runs it in each page before the
 * page's scripts, as `page.addInitScript(recordWaysOut)`.
 */
export function recordWaysOut(): void {
  // A frame of content, of an opaque origin; or a page that records already.
  if (window.origin === "null" || Reflect.has(globalThis, "provatiaWaysOut")) {
    return;
  }
  const recorded = new Map<string, WayOut>();
  Object.defineProperty(globalThis, "provatiaWaysOut", { value: recorded });
  const record = (by: WayOut["by"], address: string): void => {
    const key = `${by} ${address}`;
    if (!recorded.has(key)) {
      recorded.set(key, { by, address });
      const report = Reflect.get(globalThis, "provatiaWayOut") as
        ((way: WayOut) => void) | undefined;
      report?.({ by, address });
    }
  };
  const resolved = (address: string, base: string): string => {
    try {
      return new URL(address, base).href;
    } catch {
      return address;
    }
  };
  const read = (element: Element): void => {
    const target = element.getAttribute("target");
    if (target !== null && target !== "" && target !== "_self") {
      record("target", target);
    }
    const href = element.getAttribute("href");
    if (href !== null && ["a", "area", "base"].includes(element.localName)) {
      record("link", resolved(href, element.baseURI));
    }
    // A form without an action submits to its own page.
    for (const name of ["action", "formaction"]) {
      const action = element.getAttribute(name);
      if (action !== null) {
        record("form", resolved(action, element.baseURI));
      }
    }
  };
  const readAll = (node: Node): void => {
    if (node instanceof Element) {
      read(node);
    }
    if (
      node instanceof Element ||
      node instanceof DocumentFragment ||
      node instanceof Document
    ) {
      for (const element of node.querySelectorAll("*")) {
        read(element);
      }
    }
  };
  const observer = new MutationObserver((changes) => {
    for (const change of changes) {
      if (change.type === "attributes") {
        read(change.target as Element);
      }
      change.addedNodes.forEach(readAll);
    }
  });
  const watched: MutationObserverInit = {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["href", "target", "action", "formaction"],
  };
  observer.observe(document, watched);
  readAll(document);
  const attachShadow = Object.getOwnPropertyDescriptor(
    Element.prototype,
    "attachShadow",
  )?.value as Element["attachShadow"];
  Element.prototype.attachShadow = function (
    this: Element,
    init: ShadowRootInit,
  ): ShadowRoot {
    const root = attachShadow.call(this, init);
    observer.observe(root, watched);
    return root;
  };
  // A link clicked without being placed in the page, as a download is.
  const click = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "click")
    ?.value as HTMLElement["click"];
  HTMLAnchorElement.prototype.click = function (this: HTMLAnchorElement) {
    read(this);
    click.call(this);
  };
  window.open = (address?: string | URL) => {
    record("window", resolved(String(address ?? ""), document.baseURI));
    return null;
  };
}

/** The ways out the page of `recordWaysOut` has recorded so far. */
export function recordedWaysOut(): WayOut[] {
  const recorded: unknown = Reflect.get(globalThis, "provatiaWaysOut");
  return recorded instanceof Map
    ? [...(recorded.values() as Iterable<WayOut>)]
    : [];
}

/**
 * The ways of `ways` that leave the addresses that begin with one of
 * `within`: a `target` and a window always do.
 */
export function waysOutOf(
  ways: readonly WayOut[],
  within: readonly string[],
): WayOut[] {
  return ways.filter(
    ({ by, address }) =>
      by === "target" ||
      by === "window" ||
      !within.some((prefix) => address.startsWith(prefix)),
  );
}
