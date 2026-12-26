// An iPhone in the simulator: its glass and buttons by Appium's XCUITest
// driver and simctl, its Safari by the web inspector, which only reads the
// page and never presses anything in it.
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

import { Pages, sourceOf } from "./page.mjs";

const APPIUM = "http://127.0.0.1:4723";
const SAFARI = "com.apple.mobilesafari";

export class IPhone extends Pages {
  kind = "iphone";
  #session;
  #context;
  #offset;
  #keys = new Map();

  constructor({ pictures, udid, version, wda, prefix = "", capabilities = {} }) {
    super();
    this.pictures = pictures;
    this.udid = udid;
    this.version = version;
    this.wda = wda;
    this.prefix = prefix;
    this.capabilities = capabilities;
    mkdirSync(pictures, { recursive: true });
  }

  simctl(...args) {
    const { stdout, stderr } = spawnSync("xcrun", ["simctl", ...args], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
    return (stdout + stderr).trim();
  }

  async call(method, path, body, seconds = 180) {
    const answer = await fetch(`${APPIUM}${path}`, {
      method,
      headers: { "content-type": "application/json" },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      signal: AbortSignal.timeout(seconds * 1000),
    });
    const { value } = await answer.json();
    if (!answer.ok) throw new Error(`${method} ${path.replace(/^\/session\/[^/]+/, "")}: ${value?.error}: ${String(value?.message).slice(0, 500)}`);
    return value;
  }
  on(method, path, body, seconds) {
    return this.call(method, `/session/${this.#session}${path}`, body, seconds);
  }
  mobile(command, args = {}, seconds) {
    return this.on("POST", "/execute/sync", { script: `mobile: ${command}`, args: [args] }, seconds);
  }

  async start() {
    const begun = Date.now();
    // The agent that Appium keeps ready may not start on an older system, for
    // which the Mac's own Xcode then builds one.
    const ready = { "appium:usePreinstalledWDA": true, "appium:prebuiltWDAPath": this.wda };
    const sessionId = await this.#begin(ready).catch((error) => {
      this.note(`no session with the agent kept ready: ${String(error).slice(0, 400)}`);
      return this.#begin({ "appium:showXcodeLog": true, "appium:wdaLaunchTimeout": 800000, "appium:wdaConnectionTimeout": 800000 });
    });
    this.#session = sessionId;
    this.note(`a session began after ${Math.round((Date.now() - begun) / 1000)} s`);
    // What WebDriverAgent turns off, and every phone has on.
    await this.on("POST", "/appium/settings", { settings: { keyboardAutocorrection: 1, keyboardPrediction: 1, nativeWebTapStrict: true } });
    await this.#measure();
    this.note(`the glass is ${this.width} x ${this.height} points`);
    await this.calm();
  }
  async #begin(agent) {
    const { sessionId } = await this.call(
      "POST",
      "/session",
      {
        capabilities: {
          alwaysMatch: {
            platformName: "iOS",
            browserName: "Safari",
            "appium:automationName": "XCUITest",
            "appium:udid": this.udid,
            "appium:platformVersion": this.version,
            "appium:deviceName": "phone",
            "appium:wdaLaunchTimeout": 400000,
            "appium:wdaConnectionTimeout": 400000,
            "appium:simulatorStartupTimeout": 400000,
            "appium:webviewConnectTimeout": 90000,
            "appium:webviewConnectRetries": 60,
            "appium:safariInitialUrl": "https://exams.sekolah.test/plain/fields.html",
            "appium:noReset": true,
            "appium:newCommandTimeout": 7000,
            "appium:webviewAtomWaitTimeout": 12000,
            "appium:skipLogCapture": true,
            ...agent,
            ...this.capabilities,
          },
        },
      },
      900,
    );
    return sessionId;
  }
  /** The size of the glass, as it is held. */
  async #measure() {
    await this.on("POST", "/context", { name: "NATIVE_APP" });
    const rect = await this.on("GET", "/window/rect");
    this.#context = undefined;
    this.width = rect.width;
    this.height = rect.height;
  }
  /** Waits until the phone, which sets itself up at its first start, leaves the Mac some time. */
  async calm(seconds = 240) {
    const deadline = Date.now() + seconds * 1000;
    const load = () => Number(spawnSync("sysctl", ["-n", "vm.loadavg"], { encoding: "utf8" }).stdout.trim().split(" ")[1]);
    const loads = [load()];
    let took;
    do {
      const begun = Date.now();
      await this.native(/^nothing$/).catch(() => []);
      took = Date.now() - begun;
      loads.push(load());
      if (took < 2500 && loads.at(-1) < 25) break;
      await sleep(15_000);
    } while (Date.now() < deadline);
    this.note(`the phone answers in ${took} ms, and the load of the Mac was ${loads.map(Math.round).join(" ")}`);
  }

  // ---- the page

  /**
   * Goes to the tab in sight. Safari shows the tab that has an address already
   * where it is asked for it, so the newest is not always the one; and one
   * behind another answers nothing at all.
   */
  async #web(seconds = 100) {
    if (this.#context?.startsWith("WEBVIEW")) return;
    const deadline = Date.now() + seconds * 1000;
    const seen = [];
    const order = (id) => Number(id.split(".").at(-1));
    for (;;) {
      const contexts = await this.on("GET", "/contexts").catch(() => []);
      const tabs = contexts.map((context) => String(context.id ?? context)).filter((id) => id.startsWith("WEBVIEW"));
      for (const tab of tabs.sort((one, other) => order(other) - order(one))) {
        const state = await this.on("POST", "/context", { name: tab })
          .then(() => this.on("POST", "/execute/sync", { script: "return document.visibilityState", args: [] }, 30))
          .catch((error) => String(error).slice(0, 60));
        if (state === "visible") {
          this.#context = tab;
          return;
        }
        seen.push(`${tab} ${state}`);
      }
      if (Date.now() > deadline) throw new Error(`no page in sight: ${seen.slice(-5).join("; ")}`);
      await sleep(1000);
    }
  }
  /** The page in front, as after a link opened another tab. */
  async attach() {
    this.#context = undefined;
    await this.#web();
    return this.js(() => location.href);
  }
  async js(fn, ...args) {
    await this.#web();
    const source = `try { return JSON.stringify({ ok: ${sourceOf(fn, args)} ?? null }); } catch (error) { return JSON.stringify({ failed: String(error) + " " + (error.stack ?? "") }); }`;
    // A page that is only just loading takes a question with it as it goes.
    let answer;
    for (let turn = 0; ; turn += 1) {
      try {
        answer = await this.on("POST", "/execute/sync", { script: source, args: [] }, 40);
        break;
      } catch (error) {
        if (turn === 3 || !/no such window|context|closed|not.*connect|page|frame|target|time/i.test(String(error))) throw error;
        await sleep(1000);
        this.#context = undefined;
        await this.#web().catch(() => {});
      }
    }
    const { ok, failed } = JSON.parse(answer);
    if (failed) throw new Error(failed);
    return ok;
  }
  /** Opens `url` as a link in another app does. */
  async open(url) {
    this.simctl("openurl", this.udid, url);
    await sleep(2500);
    return this.attach();
  }
  async reload() {
    await this.js(() => { setTimeout(() => location.reload(), 50); });
    await sleep(2500);
    return this.attach();
  }

  async shot(name) {
    this.simctl("io", this.udid, "screenshot", `${this.pictures}/${this.prefix.trim()}${name}.png`);
  }

  // ---- the glass

  /** Learns where the page stands on the glass, by a touch nobody else feels. */
  async calibrate() {
    const x = this.width / 2;
    const y = Math.round(this.height * 0.4);
    await this.js(() => {
      const cover = document.createElement("div");
      cover.id = "cover";
      cover.style.cssText = "position:fixed;inset:-50vh 0;z-index:2147483647;opacity:0.01;background:#fff;pointer-events:auto";
      document.documentElement.append(cover);
      cover.addEventListener("touchstart", (event) => {
        const [touch] = event.touches;
        window.__cover = [touch.clientX, touch.clientY, innerHeight, visualViewport.scale, visualViewport.offsetLeft, visualViewport.offsetTop];
        event.preventDefault();
      }, { passive: false });
    });
    await this.mobile("tap", { x, y });
    await sleep(400);
    const felt = await this.js(() => {
      document.getElementById("cover")?.remove();
      const felt = window.__cover;
      delete window.__cover;
      return felt ?? null;
    });
    if (!felt) throw new Error("the glass was touched and the page felt nothing");
    const [cx, cy, innerHeight, scale, left, top] = felt;
    this.#offset = { x: x - (cx - left) * scale, y: y - (cy - top) * scale };
    this.note(`the page begins ${this.#offset.y.toFixed(1)} below the top of the glass and ${this.#offset.x.toFixed(1)} from its side, ${innerHeight} high`);
  }
  async onGlass(x, y) {
    if (this.#offset === undefined) await this.calibrate();
    const view = await this.view();
    return [this.#offset.x + (x - view.left) * view.scale, this.#offset.y + (y - view.top) * view.scale];
  }
  missed(dx, dy) {
    if (this.#offset) {
      this.#offset.x += dx;
      this.#offset.y += dy;
    }
  }
  forgetPlace() {
    this.#offset = undefined;
  }

  /** Has fingers do `steps`: each finger's moves, as W3C actions. */
  async fingers(...paths) {
    await this.on("POST", "/actions", {
      actions: paths.map((path, index) => ({
        type: "pointer",
        id: `finger${index}`,
        parameters: { pointerType: "touch" },
        actions: path,
      })),
    }, 300);
  }
  static move = (x, y, duration = 0) => ({ type: "pointerMove", duration, x: Math.round(x), y: Math.round(y), origin: "viewport" });
  static down = { type: "pointerDown", button: 0 };
  static up = { type: "pointerUp", button: 0 };
  static pause = (duration) => ({ type: "pause", duration });

  async tapGlass(x, y) {
    const { move, down, up, pause } = IPhone;
    await this.fingers([move(x, y), down, pause(60), up]);
  }
  async tapAt(x, y) {
    await this.tapGlass(...(await this.onGlass(x, y)));
  }
  async tapTwice(x, y, apart = 0.08) {
    const [gx, gy] = await this.onGlass(x, y);
    const { move, down, up, pause } = IPhone;
    await this.fingers([move(gx, gy), down, pause(50), up, pause(apart * 1000), down, pause(50), up]);
  }
  async holdAt(x, y, milliseconds = 900) {
    const [gx, gy] = await this.onGlass(x, y);
    const { move, down, up, pause } = IPhone;
    await this.fingers([move(gx, gy), down, pause(milliseconds), up]);
  }
  async drag([x1, y1], [x2, y2], { milliseconds = 700, held = 0 } = {}) {
    const from = await this.onGlass(x1, y1);
    const to = await this.onGlass(x2, y2);
    const { move, down, up, pause } = IPhone;
    await this.fingers([move(...from), down, pause(Math.max(held, 40)), move(...to, milliseconds), pause(120), up]);
  }
  /** Moves a finger over the glass, in parts of its width and height. */
  async swipe([x1, y1], [x2, y2], milliseconds = 300) {
    const { move, down, up } = IPhone;
    await this.fingers([move(x1 * this.width, y1 * this.height), down, move(x2 * this.width, y2 * this.height, milliseconds), up]);
    await sleep(700);
  }

  // ---- what stands on the glass beside the page

  /** The elements the phone shows itself, such as its alerts and its keyboard, each with its place. */
  async native(pattern = /.*/, types = /Key|Button|Alert|StaticText|TextField|MenuItem|Cell|Switch|Image/) {
    const source = await this.mobile("source", { format: "xml", excludedAttributes: "accessible,index,traits" }, 240);
    const found = [];
    for (const [, tag, rest] of source.matchAll(/<XCUIElementType(\w+)([^>]*)>/g)) {
      if (!types.test(tag)) continue;
      const read = (name) => new RegExp(`\\b${name}="([^"]*)"`).exec(rest)?.[1];
      const each = { type: tag, name: read("name") ?? "", label: read("label") ?? "", value: read("value"), visible: read("visible"), x: Number(read("x")), y: Number(read("y")), width: Number(read("width")), height: Number(read("height")) };
      if (pattern.test(each.name) || pattern.test(each.label)) found.push(each);
    }
    return found;
  }
  async tapNative(pattern, types) {
    const [found] = await this.native(pattern, types);
    if (!found) throw new Error(`the phone shows no ${pattern}`);
    await this.tapGlass(found.x + found.width / 2, found.y + found.height / 2);
    return found;
  }
  /** What an alert of the phone says, with its buttons, or null. */
  async alert() {
    try {
      const text = await this.on("GET", "/alert/text");
      const buttons = await this.mobile("alert", { action: "getButtons" }).catch(() => []);
      return { text, buttons };
    } catch {
      return null;
    }
  }
  answerAlert(buttonLabel) {
    return this.mobile("alert", { action: "accept", buttonLabel });
  }
  /** The question for the microphone: reads, refuses, or grants it. */
  async permission(what) {
    const shown = await this.alert();
    if (what === "read") return shown;
    const pressed = [];
    for (let turn = 0; turn < 3; turn += 1) {
      const asked = turn === 0 ? shown : await this.alert();
      if (!asked) break;
      const refusing = /don.t|jangan|tolak|cancel|batal/i;
      const label = what === "refuse" ? asked.buttons.find((button) => refusing.test(button)) : asked.buttons.find((button) => !refusing.test(button));
      pressed.push(`${asked.text.replace(/\n/g, " ")} -> ${label}`);
      if (turn > 0) await this.shot(`asked-by-the-system-${turn}`);
      // By a touch of the glass, as a candidate does it; the driver's own way
      // of refusing was followed by a recording.
      const [button] = await this.native(new RegExp(`^${label}$`), /Button/);
      if (button) await this.tapGlass(button.x + button.width / 2, button.y + button.height / 2);
      else await this.answerAlert(label);
      await sleep(1500);
      if (what === "refuse") break;
    }
    this.note("pressed", pressed);
    return pressed;
  }

  /** Presses the command for a translation in Safari's page menu, and yes to what it asks first; says what the menu holds. */
  async translate(name) {
    const held = async () => (await this.native(/./, /Button|Cell|MenuItem|StaticText|Switch/)).filter(({ width, height }) => width > 0 && height > 0);
    const words = ({ name, label }) => label || name;
    await this.tapNative(/^(PageFormatMenuButton|Menu Halaman|Page Menu)$/i, /Button/);
    await sleep(2200);
    await this.shot(name);
    const menu = await held();
    const command = menu.find((each) => /terjemah|translat/i.test(words(each)));
    if (!command) {
      await this.tapGlass(this.width / 2, this.height * 0.2);
      await sleep(1200);
      return `no translation among ${menu.map(words).join(" | ").slice(0, 700)}`;
    }
    const pressed = [];
    let next = command;
    for (let turn = 1; next && turn < 5; turn += 1) {
      pressed.push(words(next));
      await this.tapGlass(next.x + next.width / 2, next.y + next.height / 2);
      await sleep(2500);
      await this.shot(`${name}-${turn}`);
      const shown = await held();
      next = shown.find((each) => /Button|Cell/.test(each.type) && !pressed.includes(words(each)) && /^(aktifkan|enable|lanjut|continue|ok$|terjemahkan|translate|indonesia|bahasa indonesia)/i.test(words(each)));
    }
    return { pressed, "on the glass": (await held()).map(words).join(" | ").slice(0, 500) };
  }

  /** Puts away what lies over the page, as a menu or a sheet. */
  async dismiss() {
    const [cancel] = await this.native(/^(Cancel|Batal|Batalkan|Close|Tutup)$/, /Button/).catch(() => []);
    if (cancel) await this.tapGlass(cancel.x + cancel.width / 2, cancel.y + cancel.height / 2);
    else await this.tapGlass(this.width / 2, this.height * 0.14);
    await sleep(900);
  }

  // ---- the keyboard on the glass

  async keyboardShown() {
    return this.mobile("isKeyboardShown").catch(async () => (await this.on("GET", "/appium/device/is_keyboard_shown")) === true);
  }
  /** Reads where the keys stand, once for each face of the keyboard. */
  async readKeys(face) {
    const keys = new Map();
    for (const key of await this.native(/.*/, /^(Key|Button)$/)) {
      if (key.y < this.height * 0.4 || !(key.width > 0)) continue;
      const place = [key.x + key.width / 2, key.y + key.height / 2];
      for (const name of [key.name, key.label]) if (name && !keys.has(name)) keys.set(name, place);
    }
    this.#keys.set(face, keys);
    return keys;
  }
  forgetKeys() {
    this.#keys.clear();
  }
  get faces() {
    return this.#keys;
  }
  async type(text, options) {
    await this.keyboard.type(this, text, options);
    await sleep(400);
  }
  async key(name) {
    await this.keyboard.press(this, name);
    await sleep(300);
  }
  /** Writes `word` in one stroke from letter to letter, as a thumb that swipes does. */
  async glide(word) {
    const { move, down, up, pause } = IPhone;
    const places = await this.keyboard.placesOf(this, word);
    await this.fingers([move(...places[0]), down, ...places.slice(1).flatMap((place) => [move(...place, 220), pause(30)]), up]);
    await sleep(900);
  }
  /** Types as XCTest does, by keys of its own. */
  async typeKeys(text) {
    await this.on("POST", "/actions", {
      actions: [{ type: "key", id: "keys", actions: [...text].flatMap((value) => [{ type: "keyDown", value }, { type: "keyUp", value }]) }],
    });
    await sleep(400);
  }
  /** Pastes `text` from the clipboard into the field of `selector`, by the menu over it. */
  async paste(text, selector) {
    spawnSync("xcrun", ["simctl", "pbcopy", this.udid], { input: text });
    await this.pasteHeld(selector);
  }
  /** Pastes what the clipboard holds. */
  async pasteHeld(selector) {
    // The page may have a button of the same name: the one of the phone was
    // not there before.
    const named = () => this.native(/^(Paste|Tempel|Tempelkan)$/, /MenuItem|Button|StaticText/);
    const at = ({ type, x, y }) => `${type} ${Math.round(x)},${Math.round(y)}`;
    const box = await this.box(selector);
    const before = (await named()).map(at);
    for (let turn = 0; turn < 3; turn += 1) {
      await this.holdAt(box.cx, box.cy, 900);
      await sleep(1500);
      const found = (await named()).filter((each) => each.width > 0 && !before.includes(at(each)));
      const [item] = [...found.filter(({ type }) => type === "MenuItem"), ...found];
      if (item) {
        this.note("the phone's menu has", found.map(at));
        await this.tapGlass(item.x + item.width / 2, item.y + item.height / 2);
        await sleep(1200);
        return;
      }
      await this.shot(`no-paste-${turn}`);
    }
    throw new Error("the phone's menu holds no paste");
  }
  async hideKeyboard() {
    // The tick over Safari's keyboard, as a candidate puts it away.
    const buttons = await this.native(/.*/, /Button/);
    const done = buttons.find(({ name, label, y }) => y > this.height * 0.3 && [name, label].some((words) => /^(Done|Selesai)$/i.test(words)));
    if (done) {
      await this.tapGlass(done.x + done.width / 2, done.y + done.height / 2);
    } else if (await this.keyboardShown()) {
      this.note("no tick over the keyboard among", buttons.map(({ name, label }) => `${name}|${label}`).join(" "));
      await this.js(() => P.focused()?.blur());
    }
    await sleep(900);
  }

  // ---- the life of the phone

  async home() {
    await this.mobile("pressButton", { name: "home" });
    await sleep(1200);
  }
  async back() {
    await this.mobile("activateApp", { bundleId: SAFARI });
    await sleep(1500);
    return this.attach();
  }
  async lock() {
    await this.mobile("lock");
    await sleep(800);
  }
  async unlock() {
    await this.mobile("unlock");
    await sleep(1200);
    return this.attach();
  }
  async rotate(sideways) {
    await this.on("POST", "/orientation", { orientation: sideways ? "LANDSCAPE" : "PORTRAIT" });
    await sleep(2000);
    await this.#measure();
    this.forgetPlace();
    this.forgetKeys();
  }
  /** The largest text of the phone's settings, or the usual one. */
  async largeText(on) {
    this.simctl("ui", this.udid, "content_size", on ? "accessibility-extra-extra-extra-large" : "large");
    await sleep(2500);
  }
  async dark(on) {
    this.simctl("ui", this.udid, "appearance", on ? "dark" : "light");
    await sleep(2000);
  }
  /** Two fingers that spread. */
  async pinch(scaleFactor) {
    const { move, down, up, pause } = IPhone;
    const [x, y] = [this.width / 2, this.height * 0.45];
    const finger = (way) => [move(x, y + way * 30), down, pause(80), move(x, y + way * 30 * scaleFactor * 1.4, 600), pause(80), up];
    await this.fingers(finger(-1), finger(1));
  }
  /** Ends the process of the page, as iOS does for want of memory. */
  killPage() {
    const processes = execFileSync("ps", ["-axo", "pid,command"], { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 });
    const pids = processes.split("\n").filter((line) => line.includes("com.apple.WebKit.WebContent") && line.includes(this.udid)).map((line) => line.trim().split(" ")[0]);
    for (const pid of pids) spawnSync("kill", ["-9", pid]);
    return pids.length;
  }
  async terminate() {
    await this.mobile("terminateApp", { bundleId: SAFARI });
    this.#context = undefined;
    await sleep(800);
  }
  async close() {
    if (this.#session) await this.call("DELETE", `/session/${this.#session}`, undefined, 60).catch(() => {});
  }
}
