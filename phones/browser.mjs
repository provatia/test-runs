// One of Playwright's browsers in the size of a phone, behind the interface
// of the phones: tries a scenario before it goes to a phone, and shows which
// finding a test of the repository could hold. It has no keyboard on its
// glass, and plays going to the background.
import { mkdirSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { setTimeout as sleep } from "node:timers/promises";

import { Pages, sourceOf } from "./page.mjs";
import { ROOT } from "./staff.mjs";

const playwright = createRequire(`${ROOT}/tools/end-to-end/package.json`)("@playwright/test");
const SIZES = { chromium: [360, 696, 2], firefox: [360, 696, 2], webkit: [375, 549, 2] };

export class Browser extends Pages {
  kind = "browser";
  #browser;
  #context;
  #page;
  #line;
  /** Whether the question for the microphone waits for its answer. */
  #asks = false;

  constructor({ pictures, engine }) {
    super();
    this.pictures = pictures;
    this.engine = engine;
    mkdirSync(pictures, { recursive: true });
  }
  async start() {
    const [width, height, scale] = SIZES[this.engine];
    [this.width, this.height] = [width, height];
    this.#browser = await playwright[this.engine].launch({
      args: this.engine === "chromium" ? ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"] : [],
    });
    this.#context = await this.#browser.newContext({
      viewport: { width, height },
      deviceScaleFactor: scale,
      hasTouch: true,
      ...(this.engine === "firefox" ? {} : { isMobile: true }),
      locale: process.env.PHONES_LOCALE?.replace("_", "-") ?? "id-ID",
      timezoneId: "Asia/Jakarta",
    });
    // The plain pages, which nginx hands out where a phone asks.
    await this.#context.route("**/plain/**", (route) =>
      route.fulfill({ path: `${ROOT}/phones${new URL(route.request().url()).pathname}`, contentType: "text/html" }),
    );
    // What line.mjs does between a phone and the services.
    this.#line = createServer((request, response) => {
      const mode = new URL(request.url, "http://line").searchParams.get("mode") ?? "pass";
      this.#context.setOffline(mode !== "pass").then(() => response.end(mode));
    }).listen(9999, "127.0.0.1");
    this.#page = await this.#context.newPage();
    this.note(`${this.engine} ${this.#browser.version()}`);
  }
  /** Opens `url` in a tab of its own, as a phone does. */
  async open(url) {
    // Each open page holds a request, and HTTP/1.1 gives a browser six.
    for (const page of this.#context.pages().slice(0, -1)) await page.close();
    this.#page = await this.#context.newPage();
    this.#page.on("pageerror", (error) => this.note("the page threw", String(error).slice(0, 300)));
    await this.#page.goto(url);
    await sleep(300);
  }
  attach() {
    return this.js(() => location.href);
  }
  async reload() {
    await this.#page.reload();
  }
  js(fn, ...args) {
    return this.#page.evaluate(sourceOf(fn, args));
  }
  async shot(name) {
    await this.#page.screenshot({ path: `${this.pictures}/${this.prefix.trim()}${name}.png` });
  }

  /** The place in what is seen, by which the protocol presses, of a place in the page. */
  async onGlass(x, y) {
    const view = await this.view();
    return [(x - view.left) * view.scale, (y - view.top) * view.scale];
  }
  missed() {}
  forgetPlace() {}
  /** Writes as a keyboard that composes, each of `drafts` in the place of the one before, and `text` in the end: Chromium alone. */
  async compose(drafts, text, apart = 120) {
    const protocol = await this.#context.newCDPSession(this.#page);
    for (const draft of drafts) {
      if (typeof draft === "number") {
        await sleep(draft);
        continue;
      }
      await protocol.send("Input.imeSetComposition", { text: draft, selectionStart: draft.length, selectionEnd: draft.length });
      await sleep(apart);
    }
    if (text !== undefined) await protocol.send("Input.insertText", { text });
    await protocol.detach();
  }
  async tapAt(x, y) {
    await this.#page.touchscreen.tap(...(await this.onGlass(x, y)));
  }
  async tapTwice(x, y, apart = 0.08) {
    await this.tapAt(x, y);
    await sleep(apart * 1000);
    await this.tapAt(x, y);
  }
  async holdAt() {}
  /** A finger's way over the glass, by the protocol of Chromium, and by the mouse elsewhere. */
  async drag(from, to, options) {
    await this.#move(await this.onGlass(...from), await this.onGlass(...to), options);
  }
  async #move([x1, y1], [x2, y2], { milliseconds = 700 } = {}) {
    const steps = Math.max(4, Math.round(milliseconds / 25));
    const at = (step) => ({ x: x1 + ((x2 - x1) * step) / steps, y: y1 + ((y2 - y1) * step) / steps });
    if (this.engine === "chromium") {
      const protocol = await this.#context.newCDPSession(this.#page);
      await protocol.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [at(0)] });
      for (let step = 1; step <= steps; step += 1) {
        await protocol.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [at(step)] });
        await sleep(25);
      }
      await protocol.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      await protocol.detach();
      return;
    }
    await this.#page.mouse.move(x1, y1);
    await this.#page.mouse.down();
    for (let step = 1; step <= steps; step += 1) await this.#page.mouse.move(at(step).x, at(step).y);
    await this.#page.mouse.up();
  }
  async swipe([x1, y1], [x2, y2], milliseconds) {
    await this.#move([x1 * this.width, y1 * this.height], [x2 * this.width, y2 * this.height], { milliseconds });
    await sleep(500);
  }

  async native() {
    return [];
  }
  /** Chooses the option that `pattern` names of the list with the focus, which a phone shows itself. */
  async tapNative(pattern) {
    const chosen = await this.js((source) => {
      const list = P.focused();
      const option = list?.tagName === "SELECT" && [...list.options].find((each) => new RegExp(source, "i").test(each.label));
      if (!option) return null;
      list.value = option.value;
      list.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
      list.dispatchEvent(new Event("change", { bubbles: true }));
      return option.label;
    }, pattern.source);
    if (chosen === null) throw new Error(`no phone to show ${pattern}`);
    return chosen;
  }
  /** Leaves the question for the microphone unanswered on each later page, as a phone does until it is touched. */
  async forgetPermission() {
    if (this.#asks) return;
    this.#asks = true;
    await this.#context.addInitScript(() => {
      if (top === self) {
        // The frame it is asked through runs no script, and so no timer and no promise of its own.
        self.waitsForAnswer = (devices, ask) => async (constraints) => {
          self.asksForMicrophone = true;
          while (!self.answersMicrophone) await new Promise((resolve) => setTimeout(resolve, 50));
          self.asksForMicrophone = false;
          if (self.answersMicrophone === "refuse") {
            self.answersMicrophone = undefined;
            throw new DOMException("refused", "NotAllowedError");
          }
          return ask.call(devices, constraints);
        };
      }
      const devices = navigator.mediaDevices;
      try {
        if (devices) devices.getUserMedia = top.waitsForAnswer(devices, devices.getUserMedia);
      } catch {
        // A frame of another origin asks for none.
      }
    });
  }
  async permission(what) {
    if (!this.#asks) return ["a browser that grants by itself"];
    if (what === "read") return this.js(() => (window.asksForMicrophone ? ["asks for the microphone"] : []));
    await this.js((answer) => { window.answersMicrophone = answer; }, what);
    await sleep(300);
    return [what];
  }
  async dismiss() {}

  async keyboardShown() {
    return false;
  }
  async type(text) {
    await this.#page.keyboard.type(text, { delay: 5 });
    await sleep(100);
  }
  async typeKeys(text) {
    await this.#page.keyboard.insertText(text);
  }
  async paste(text) {
    await this.#page.keyboard.insertText(text);
  }
  async key(name) {
    const key = { delete: "Backspace", return: "Enter", space: " " }[name];
    if (key) await this.#page.keyboard.press(key);
  }
  async hideKeyboard() {}

  /** Has the page believe that it is hidden or shown. */
  async #show(state) {
    await this.js((state) => {
      Object.defineProperty(document, "visibilityState", { get: () => state, configurable: true });
      Object.defineProperty(document, "hidden", { get: () => state === "hidden", configurable: true });
      document.dispatchEvent(new Event("visibilitychange"));
    }, state);
  }
  home = () => this.#show("hidden");
  back = () => this.#show("visible");
  lock = () => this.#show("hidden");
  unlock = () => this.#show("visible");
  killForMemory = async () => "still there, as no phone ends it";
  killPage = () => 0;
  terminate = async () => {};
  shell = () => "";
  async rotate(sideways) {
    const [width, height] = SIZES[this.engine];
    [this.width, this.height] = sideways ? [height + 100, width - 100] : [width, height];
    await this.#page.setViewportSize({ width: this.width, height: this.height });
    await sleep(300);
  }
  /** The window as high as a phone's keyboard leaves it, where the page asks for that. */
  async shrink(height) {
    await this.#page.setViewportSize({ width: this.width, height: height ?? SIZES[this.engine][1] });
    await sleep(300);
  }
  async largeText(on) {
    this.note(`large text is ${on}, which this browser does not have`);
  }
  async dark(on) {
    await this.#page.emulateMedia({ colorScheme: on ? "dark" : "light" });
  }
  async pinch(factor) {
    if (this.engine !== "chromium") return;
    const protocol = await this.#context.newCDPSession(this.#page);
    await protocol.send("Emulation.setPageScaleFactor", { pageScaleFactor: factor });
  }
  async close() {
    this.#line.close();
    await this.#browser.close();
  }
}

/** The keyboard of a computer, which has one face. */
export class PlainKeyboard {
  reset() {}
}
