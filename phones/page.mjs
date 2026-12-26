// What the scenarios ask of a page. The text of `PAGE` runs before each
// function that a scenario has the page run, and gives it `P`.
export const PAGE = String.raw`
const P = {
  parent: (e) => e.assignedSlot ?? e.parentElement ?? e.getRootNode().host ?? null,
  every(root) {
    const found = [];
    const walk = (r) => {
      for (const e of r.querySelectorAll("*")) {
        found.push(e);
        if (e.shadowRoot) walk(e.shadowRoot);
      }
    };
    walk(root);
    return found;
  },
  shown(e) {
    if (!e.isConnected || !(e.checkVisibility ? e.checkVisibility({ visibilityProperty: true }) : e.getClientRects().length > 0)) return false;
    const box = e.getBoundingClientRect();
    return box.width > 0 && box.height > 0;
  },
  text(e) {
    // The words drawn, in the order of the flat tree.
    let out = "";
    const block = /^(P|DIV|H[1-6]|LI|TR|SECTION|HEADER|FOOTER|UL|OL|DL|DT|DD|TABLE|BUTTON|LABEL|LEGEND|FIELDSET|OPTION|NAV|MAIN|BR)$/;
    const walk = (n) => {
      if (n.nodeType === 3) { out += n.data; return; }
      if (n.nodeType !== 1) return;
      if (/^(STYLE|SCRIPT|TEMPLATE|NOSCRIPT|TITLE)$/.test(n.tagName)) return;
      if (n.tagName !== "SLOT" && n.checkVisibility && getComputedStyle(n).display !== "contents" && !n.checkVisibility({ visibilityProperty: true })) return;
      if (block.test(n.tagName)) out += "\n";
      const kids = n.shadowRoot ? n.shadowRoot.childNodes : n.tagName === "SLOT" && n.assignedNodes().length > 0 ? n.assignedNodes() : n.childNodes;
      for (const kid of kids) walk(kid);
      if (block.test(n.tagName)) out += "\n";
    };
    walk(e);
    return out.replace(/[ \t\u00a0]+/g, " ").replace(/ ?\n[ \n]*/g, "\n").trim();
  },
  name: (e) => (e.getAttribute("aria-label") ?? (e.labels && e.labels.length ? P.text(e.labels[0]) : "") ?? "") || P.text(e),
  // "a >> b|words": each b that shows the words, inside an a, through open
  // shadow roots; and "a >> b, c >> d" either of the two ways.
  find(selector) {
    const found = new Set();
    for (const way of selector.split(/,\s*(?=[^,]*>>)/)) {
      let within = [document];
      for (const step of way.split(" >> ")) {
        const [css, words] = step.split("|");
        const next = new Set();
        for (const outer of within) {
          const all = outer === document ? P.every(document) : [...(outer.shadowRoot ? P.every(outer.shadowRoot) : []), ...P.every(outer)];
          for (const e of all) if (e.matches(css) && P.shown(e) && (words === undefined || P.name(e).includes(words))) next.add(e);
        }
        within = [...next];
      }
      for (const e of within) found.add(e);
    }
    return [...found];
  },
  vv() {
    const v = visualViewport;
    const r = (n) => Math.round(n * 100) / 100;
    return { left: r(v.offsetLeft), top: r(v.offsetTop), width: r(v.width), height: r(v.height), scale: r(v.scale), innerWidth, innerHeight, scrollY: r(scrollY), scrollX: r(scrollX), dpr: devicePixelRatio, wide: document.documentElement.scrollWidth };
  },
  at(x, y) {
    let hit = document.elementFromPoint(x, y);
    while (hit && hit.shadowRoot) {
      const inner = hit.shadowRoot.elementFromPoint(x, y);
      if (!inner || inner === hit) break;
      hit = inner;
    }
    return hit;
  },
  describe(e) {
    if (!e) return "nothing";
    if (e === document) return "document";
    const part = e.getAttribute && e.getAttribute("part");
    const host = e.getRootNode && e.getRootNode().host;
    return (e.tagName || "").toLowerCase() + (e.id ? "#" + e.id : "") + (part ? "[part=" + part + "]" : "") + (host ? " in " + host.tagName.toLowerCase() : "") + " \"" + (P.name(e) || "").slice(0, 40).replace(/\n/g, " ") + "\"";
  },
  focused() {
    let e = document.activeElement;
    while (e && e.shadowRoot && e.shadowRoot.activeElement) e = e.shadowRoot.activeElement;
    return e;
  },
  holds(outer, inner) { for (let e = inner; e; e = P.parent(e)) if (e === outer) return true; return false; },
  // Where the element stands, whether it is wholly in what the candidate sees, and what lies over its middle.
  box(e) {
    const b = e.getBoundingClientRect();
    const v = visualViewport;
    const r = (n) => Math.round(n * 10) / 10;
    const top = b.top - v.offsetTop, bottom = b.bottom - v.offsetTop, left = b.left - v.offsetLeft, right = b.right - v.offsetLeft;
    const inSight = top >= -0.5 && bottom <= v.height + 0.5 && left >= -0.5 && right <= v.width + 0.5;
    const partly = bottom > 0 && top < v.height && right > 0 && left < v.width;
    const x = Math.min(Math.max(b.left + b.width / 2, v.offsetLeft + 1), v.offsetLeft + v.width - 1);
    const y = Math.min(Math.max(b.top + b.height / 2, v.offsetTop + 1), v.offsetTop + v.height - 1);
    const hit = P.at(x, y);
    const isHit = hit !== null && (P.holds(e, hit) || P.holds(hit, e));
    return { x: b.left, y: b.top, width: r(b.width), height: r(b.height), top: r(top), bottom: r(bottom), left: r(left), right: r(right), sight: inSight ? "whole" : partly ? "part" : "none", over: isHit ? null : P.describe(hit), cx: x, cy: y };
  },
  listen() {
    if (window.__presses) return;
    window.__presses = [];
    for (const kind of ["pointerdown", "pointerup", "pointercancel", "click", "touchstart"]) {
      addEventListener(kind, (event) => {
        const target = event.composedPath()[0];
        const touch = event.touches ? event.touches[0] : event;
        window.__presses.push({ kind, x: touch ? touch.clientX : null, y: touch ? touch.clientY : null, on: P.describe(target), at: Math.round(performance.now()), trusted: event.isTrusted });
        if (window.__presses.length > 200) window.__presses.shift();
      }, { capture: true, passive: true });
    }
  },
};
`;

/** The source that runs `fn` with `args` in the page after `PAGE`. */
export function sourceOf(fn, args) {
  return `(() => { ${PAGE}\nreturn (${fn.toString()})(...${JSON.stringify(args)}); })()`;
}

/** What a scenario asks most, for either phone. */
export class Pages {
  pictures;
  prefix = "";
  begun = Date.now();
  note(...words) {
    const at = ((Date.now() - this.begun) / 1000).toFixed(1).padStart(6);
    console.log(`${at} ${this.prefix}`, ...words.map((word) => (typeof word === "string" ? word : JSON.stringify(word))));
  }
  words(limit = 700) {
    return this.js((limit) => P.text(document.body).slice(0, limit), limit);
  }
  view() {
    return this.js(() => P.vv());
  }
  box(selector) {
    return this.js((selector) => {
      const found = P.find(selector);
      return found.length === 0 ? null : { ...P.box(found[0]), found: found.length, what: P.describe(found[0]) };
    }, selector);
  }
  boxes(selector, limit = 60) {
    return this.js((selector, limit) => P.find(selector).slice(0, limit).map((e) => ({ ...P.box(e), what: P.describe(e) })), selector, limit);
  }
  /** Where each of `selectors` stands in what the candidate sees. */
  async sight(selectors) {
    const seen = await this.js((selectors) => ({
      view: P.vv(),
      focused: P.describe(P.focused()),
      ...Object.fromEntries(Object.entries(selectors).map(([name, selector]) => {
        const [e] = P.find(selector);
        if (!e) return [name, "not there"];
        const b = P.box(e);
        return [name, `${b.sight} ${b.top}..${b.bottom} of ${Math.round(visualViewport.height)}${b.over ? ` under ${b.over}` : ""}`];
      })),
    }), selectors);
    return seen;
  }
  async wait(selector, seconds = 20, more = {}) {
    const deadline = Date.now() + seconds * 1000;
    for (;;) {
      const found = await this.box(selector).catch(() => null);
      if (found) return found;
      if (Date.now() > deadline) {
        if (more.optional) return null;
        await this.shot(`missing-${selector.replace(/[^a-z0-9]+/gi, "-").slice(0, 40)}`).catch(() => {});
        throw new Error(`${selector} is not there after ${seconds} s; the page says: ${(await this.words(400).catch((e) => String(e))).replace(/\n/g, " / ")}`);
      }
      await new Promise((resolve) => setTimeout(resolve, 250));
    }
  }
  async gone(selector, seconds = 20) {
    const deadline = Date.now() + seconds * 1000;
    while (await this.box(selector).catch(() => null)) {
      if (Date.now() > deadline) throw new Error(`${selector} is still there after ${seconds} s`);
      await new Promise((resolve) => setTimeout(resolve, 250));
    }
  }
  /**
   * Taps the first match of `selector` in its middle, bringing it into sight
   * first where it is not; says what the page felt.
   */
  async tap(selector, { seconds = 20, scroll = true, dx = 0, dy = 0 } = {}) {
    await this.wait(selector, seconds);
    // The place of the page on the glass is learnt before the touch that counts.
    await this.onGlass(0, 0);
    await this.js((selector, scroll) => {
      P.listen();
      window.__presses.length = 0;
      const [e] = P.find(selector);
      const b = P.box(e);
      if (scroll && (b.sight !== "whole" || b.over)) e.scrollIntoView({ block: "center", behavior: "instant" });
    }, selector, scroll);
    await new Promise((resolve) => setTimeout(resolve, 150));
    const box = await this.box(selector);
    if (box === null) throw new Error(`${selector} went as it was to be tapped`);
    await this.tapAt(box.cx + dx, box.cy + dy);
    await new Promise((resolve) => setTimeout(resolve, 120));
    const felt = await this.js(() => (window.__presses ?? []).slice(-6)).catch(() => []);
    const down = felt.find((press) => press.kind === "pointerdown" || press.kind === "touchstart");
    if (down && (Math.abs(down.x - box.cx - dx) > 3 || Math.abs(down.y - box.cy - dy) > 3)) {
      this.note(`the tap on ${selector} was meant for ${Math.round(box.cx + dx)},${Math.round(box.cy + dy)} and felt at ${Math.round(down.x)},${Math.round(down.y)} on ${down.on}`);
      this.missed(box.cx + dx - down.x, box.cy + dy - down.y);
    }
    return { box, felt };
  }
}
