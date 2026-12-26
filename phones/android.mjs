// A phone of Android: its glass and buttons by adb, its Chrome by the DevTools
// protocol, which only reads the page and never presses anything in it.
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

import { Pages, sourceOf } from "./page.mjs";

const CHROME = "com.android.chrome";

export class Android extends Pages {
  kind = "android";
  #socket;
  #next = 1;
  #waiting = new Map();
  #target;
  /** How far down the glass, in pixels of the page, the page's window begins at the bar's full height. */
  #offset;
  #offsetX = 0;
  listeners = [];

  constructor({ pictures, prefix = "" }) {
    super();
    this.pictures = pictures;
    this.prefix = prefix;
    mkdirSync(pictures, { recursive: true });
  }

  adb(...args) {
    return execFileSync("adb", args, { maxBuffer: 64 * 1024 * 1024 });
  }
  shell(command) {
    const { stdout, stderr } = spawnSync("adb", ["shell", command], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
    return (stdout + stderr).replace(/\r/g, "").trim();
  }

  async start() {
    const [, width, height] = /(\d+)x(\d+)/.exec(this.shell("wm size").split("\n").at(-1));
    this.width = Number(width);
    this.height = Number(height);
    this.density = Number(/(\d+)/.exec(this.shell("wm density").split("\n").at(-1))[1]) / 160;
    this.note(`the glass is ${width} x ${height} at ${this.density}`);
  }

  /** Opens `url` as a link in another app does. */
  async open(url, { fresh = false } = {}) {
    if (fresh) this.shell(`am force-stop ${CHROME}`);
    this.shell(`am start -W -a android.intent.action.VIEW -d '${url}' ${CHROME}`);
    this.#drop();
    await sleep(1500);
    await this.attach();
  }

  /** Opens `url` in the window of Chrome that stands inside another app, as many apps open a link. */
  async openInside(url) {
    this.shell(`am start -W -a android.intent.action.VIEW -d '${url}' --esn android.support.customtabs.extra.SESSION ${CHROME}`);
    this.#drop();
    await sleep(2500);
    await this.attach();
  }

  /** Lets go of the page until the next attach: an inspector that holds on to it keeps the screen on, and the page from being put to sleep. */
  detach() {
    this.#drop();
  }

  #drop() {
    this.#socket?.close();
    this.#socket = undefined;
  }

  async targets() {
    this.adb("forward", "tcp:9222", "localabstract:chrome_devtools_remote");
    const list = await (await fetch("http://127.0.0.1:9222/json/list")).json();
    return list.filter(({ type }) => type === "page");
  }

  /** Reads the page in the tab in front. */
  async attach(seconds = 40) {
    const deadline = Date.now() + seconds * 1000;
    let last;
    while (Date.now() < deadline) {
      try {
        const pages = await this.targets();
        // The tab in front is the first; one asleep answers nothing.
        for (const page of pages.slice(0, 3)) {
          await this.#connect(page);
          const state = await Promise.race([
            this.js(() => [document.visibilityState, location.href]),
            sleep(4000).then(() => undefined),
          ]);
          if (state?.[0] === "visible") {
            this.#target = page.id;
            await this.send("Page.enable");
            // A processor as many times slower as $PHONES_SLOWER says.
            if (process.env.PHONES_SLOWER) await this.send("Emulation.setCPUThrottlingRate", { rate: Number(process.env.PHONES_SLOWER) });
            this.listeners = [({ method, params }) => method === "Page.javascriptDialogOpening" && this.#asked(params)];
            return state[1];
          }
          last = `${page.url} ${state}`;
          this.#drop();
        }
      } catch (error) {
        last = error;
      }
      await sleep(500);
    }
    throw new Error(`no page to read: ${last}`);
  }

  /** What Chrome asks before it leaves a page: seen, and answered with yes. */
  async #asked({ type, message }) {
    await sleep(700);
    await this.shot("asked-by-chrome").catch(() => {});
    this.note("Chrome asks", type, message);
    await this.send("Page.handleJavaScriptDialog", { accept: true }).catch((error) => this.note(String(error).slice(0, 200)));
  }

  async #connect(page) {
    this.#drop();
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve, { once: true });
      socket.addEventListener("error", () => reject(new Error("the socket failed")), { once: true });
    });
    socket.addEventListener("message", ({ data }) => {
      const message = JSON.parse(data);
      if (message.id !== undefined) {
        this.#waiting.get(message.id)?.(message);
        this.#waiting.delete(message.id);
      } else {
        for (const listener of this.listeners) listener(message);
      }
    });
    socket.addEventListener("close", () => {
      for (const answer of this.#waiting.values()) answer({ error: { message: "the socket closed" } });
      this.#waiting.clear();
    });
    this.#socket = socket;
  }

  async send(method, params = {}, seconds = 60) {
    if (this.#socket === undefined || this.#socket.readyState !== WebSocket.OPEN) throw new Error("no socket");
    const id = this.#next++;
    const answer = await new Promise((resolve) => {
      const timer = setTimeout(() => resolve({ error: { message: `${method} gave no answer in ${seconds} s` } }), seconds * 1000);
      this.#waiting.set(id, (message) => {
        clearTimeout(timer);
        resolve(message);
      });
      this.#socket.send(JSON.stringify({ id, method, params }));
    });
    if (answer.error) throw new Error(`${method}: ${answer.error.message}`);
    return answer.result;
  }

  async js(fn, ...args) {
    const { result, exceptionDetails } = await this.send("Runtime.evaluate", {
      expression: sourceOf(fn, args),
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  async shot(name) {
    writeFileSync(`${this.pictures}/${this.prefix.trim()}${name}.png`, this.adb("exec-out", "screencap", "-p"));
  }

  /** Learns where the page stands on the glass, by a touch nobody else feels; the first page is drawn late on a busy machine. */
  async calibrate(turns = 6) {
    for (let turn = 1; ; turn += 1) {
      try {
        await this.#touchCover();
        return;
      } catch (error) {
        if (turn === turns) throw error;
        await sleep(3000);
      }
    }
  }
  async #touchCover() {
    const y = Math.round(this.height * 0.55);
    const x = Math.round(this.width / 2);
    await this.js(() => {
      const cover = document.createElement("div");
      cover.id = "cover";
      cover.style.cssText = "position:fixed;inset:-50vh 0;z-index:2147483647;opacity:0;pointer-events:auto";
      document.documentElement.append(cover);
      cover.addEventListener("touchstart", (event) => {
        const [touch] = event.touches;
        window.__cover = [touch.clientX, touch.clientY, innerHeight, visualViewport.scale, visualViewport.offsetLeft, visualViewport.offsetTop];
        event.preventDefault();
      }, { passive: false });
    });
    this.shell(`input tap ${x} ${y}`);
    await sleep(400);
    const felt = await this.js(() => {
      document.getElementById("cover").remove();
      const felt = window.__cover;
      delete window.__cover;
      return felt;
    });
    if (!felt) throw new Error("the glass was touched and the page felt nothing");
    const [cx, cy, innerHeight, scale, left, top] = felt;
    this.#offset = { y: y / this.density - (cy - top) * scale, innerHeight };
    this.#offsetX = x / this.density - (cx - left) * scale;
    this.note(`the page begins ${this.#offset.y.toFixed(1)} below the top of the glass and ${this.#offsetX.toFixed(1)} from its side, ${innerHeight} high`);
  }

  /** The place on the glass, in its pixels, of a place in the page. */
  async onGlass(x, y) {
    if (this.#offset === undefined) await this.calibrate();
    const view = await this.view();
    const top = this.#offset.y + this.#offset.innerHeight - view.innerHeight;
    return [
      Math.round((this.#offsetX + (x - view.left) * view.scale) * this.density),
      Math.round((top + (y - view.top) * view.scale) * this.density),
    ];
  }
  missed(dx, dy) {
    if (this.#offset) {
      this.#offset.y += dy;
      this.#offsetX += dx;
    }
  }
  forgetPlace() {
    this.#offset = undefined;
  }

  async tapAt(x, y) {
    const [gx, gy] = await this.onGlass(x, y);
    this.shell(`input tap ${gx} ${gy}`);
  }
  /** Taps `times` at one place, `apart` milliseconds from each other. */
  async tapTwice(x, y, apart = 0.08) {
    const [gx, gy] = await this.onGlass(x, y);
    this.shell(`input tap ${gx} ${gy}; sleep ${apart}; input tap ${gx} ${gy}`);
  }
  async holdAt(x, y, milliseconds = 900) {
    const [gx, gy] = await this.onGlass(x, y);
    this.shell(`input swipe ${gx} ${gy} ${gx} ${gy} ${milliseconds}`);
  }
  /** Moves a finger over the page from one place to another. */
  async drag([x1, y1], [x2, y2], { milliseconds = 700, held = 0 } = {}) {
    const [a, b] = await this.onGlass(x1, y1);
    const [c, d] = await this.onGlass(x2, y2);
    if (held > 0) this.shell(`input draganddrop ${a} ${b} ${c} ${d} ${milliseconds}`);
    else this.shell(`input swipe ${a} ${b} ${c} ${d} ${milliseconds}`);
  }
  /** Moves a finger over the glass, in parts of its width and height. */
  async swipe([x1, y1], [x2, y2], milliseconds = 300) {
    const at = (x, y) => `${Math.round(x * this.width)} ${Math.round(y * this.height)}`;
    this.shell(`input swipe ${at(x1, y1)} ${at(x2, y2)} ${milliseconds}`);
    await sleep(500);
  }

  // ---- what stands on the glass beside the page

  /** What Android and Chrome show themselves, such as their questions, each with its place. */
  async native(pattern = /./, windows = "") {
    this.shell(`rm -f /sdcard/window.xml; uiautomator dump ${windows} /sdcard/window.xml`);
    const source = this.shell("cat /sdcard/window.xml");
    const found = [];
    for (const [, rest] of source.matchAll(/<node ([^>]*?)\/?>/g)) {
      const read = (name) => new RegExp(`\\b${name}="([^"]*)"`).exec(rest)?.[1] ?? "";
      const name = [read("text"), read("content-desc")].filter(Boolean).join(" | ");
      const [left, top, right, bottom] = (read("bounds").match(/\d+/g) ?? []).map(Number);
      if (name !== "" && pattern.test(name)) found.push({ name, type: read("class").split(".").at(-1), id: read("resource-id"), package: read("package"), left, top, right, bottom });
    }
    return found;
  }
  /** As `native`, of every window, so of the keyboard's too. */
  everywhere(pattern) {
    return this.native(pattern, "--windows");
  }
  async tapNative(pattern, type = /./, windows = "") {
    const [found] = (await this.native(pattern, windows)).filter((each) => type.test(each.type));
    if (!found) throw new Error(`the phone shows no ${pattern}`);
    this.shell(`input tap ${Math.round((found.left + found.right) / 2)} ${Math.round((found.top + found.bottom) / 2)}`);
    await sleep(900);
    return found.name;
  }
  /**
   * The questions for the microphone, that of Chrome, that of Android, and the
   * bar by which Chrome asks for Android's once more: reads, refuses, or
   * grants them, one after another as they come.
   */
  async permission(what) {
    const outside = (await this.native()).filter(({ type, id, package: owner }) => owner !== "com.android.systemui" && (type === "Button" || /permission|title|text|message|positive|negative/i.test(id)));
    if (what === "read") return outside.map(({ name, type }) => `${type}: ${name}`).slice(0, 14);
    const refusing = /^(never allow|don.t allow|block|jangan pernah izinkan|jangan izinkan|tolak|blokir)/i;
    const granting = /^(allow while|while using|allow this time|only this time|allow|izinkan saat|saat aplikasi|saat menggunakan|izinkan kali ini|hanya kali ini|izinkan$)/i;
    const bar = /^(continue|lanjutkan)$/i;
    const pressed = [];
    for (let turn = 0; turn < 4; turn += 1) {
      const wanted = what === "refuse" ? refusing : granting;
      const [asked] = (await this.native(wanted)).filter(({ type }) => type === "Button");
      const [more] = asked ? [] : (await this.native(bar)).filter(({ type }) => type === "Button");
      if (!asked && !more) break;
      if (turn > 0) await this.shot(`asked-${turn}`);
      pressed.push(await this.tapNative(asked ? wanted : bar, /^Button$/));
      if (what === "refuse" && asked) break;
      await sleep(1200);
    }
    if (pressed.length === 0) throw new Error("the phone asks nothing");
    this.note("pressed", pressed);
    return pressed;
  }
  /** Takes the microphone from Chrome again, as the settings of Android do. */
  async forgetPermission() {
    this.shell("pm revoke com.android.chrome android.permission.RECORD_AUDIO; pm clear-permission-flags com.android.chrome android.permission.RECORD_AUDIO user-set user-fixed");
  }

  /** Presses Chrome's offer to translate the page or, where it makes none, the command of its menu; says which. */
  async translate(name) {
    const offer = /^(Terjemahkan|Translate)$/;
    const isOffered = (await this.native(offer)).length > 0;
    if (isOffered) return `offered: ${await this.tapNative(offer)}`;
    await this.tapNative(/kontrol google chrome|control google chrome/i, /Button|View/);
    await sleep(900);
    const command = /terjemahkan|translate/i;
    if ((await this.native(command)).length === 0) await this.swipe([0.7, 0.7], [0.7, 0.3], 300);
    await this.shot(name);
    const held = await this.native();
    if (!held.some(({ name }) => command.test(name))) {
      await this.dismiss();
      return `not offered, and no command among ${held.map(({ name }) => name).join(" ; ").slice(0, 700)}`;
    }
    return `not offered; its menu: ${await this.tapNative(command)}`;
  }

  /** Puts away what lies over the page, as a menu or another app's list. */
  async dismiss() {
    this.press("BACK");
    await sleep(900);
    await this.attach();
  }

  // ---- the keyboard on the glass

  async keyboardShown() {
    return /mInputShown=true/.test(this.shell("dumpsys input_method | grep -m3 mInputShown"));
  }
  /** Types by the keys on the glass, as the layout `keys` places them. */
  async type(text, { apart = 0.03 } = {}) {
    const commands = [];
    for (const place of this.keyboard.placesOf(text)) commands.push(`input tap ${place.map(Math.round).join(" ")}`, `sleep ${apart}`);
    for (let at = 0; at < commands.length; at += 40) this.shell(commands.slice(at, at + 40).join("; "));
    await sleep(300);
  }
  async key(name) {
    this.shell(`input tap ${this.keyboard.key(name).map(Math.round).join(" ")}`);
    await sleep(250);
  }
  /** Writes `word` in one stroke from letter to letter, as a thumb that swipes does. */
  async glide(word) {
    const places = this.keyboard.placesOf(word);
    const path = places.slice(1).flatMap((to, index) => {
      const from = places[index];
      return [0.25, 0.5, 0.75, 1, 1].map((part) => [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part]);
    });
    const at = (place) => place.map(Math.round).join(" ");
    this.shell([`input motionevent DOWN ${at(places[0])}`, ...path.map((place) => `input motionevent MOVE ${at(place)}`), `input motionevent UP ${at(places.at(-1))}`].join("; "));
    await sleep(900);
  }
  /** Has the phone rung by a caller, answered, or hung up. */
  async call(what) {
    this.note(`a call: ${what}`, this.adb("emu", "gsm", what, "5551234").toString().trim());
    await sleep(500);
  }
  /** Types as a keyboard that sends keys and composes nothing. */
  async typeKeys(text) {
    this.shell(`input text '${text.replace(/ /g, "%s").replace(/'/g, "'\\''")}'`);
    await sleep(300);
  }
  /** Pastes `text` from the clipboard into the field of `selector`, which has the focus. */
  async paste(text, selector) {
    // The page of a chat: its text is chosen and copied there.
    await this.js((text) => navigator.clipboard.writeText(text), text).catch((error) => this.note("the clipboard:", String(error).slice(0, 160)));
    this.press("PASTE");
    await sleep(600);
    void selector;
  }
  async hideKeyboard() {
    if (await this.keyboardShown()) this.shell("input keyevent KEYCODE_BACK");
    await sleep(700);
  }

  // ---- the life of the phone

  press(button) {
    return this.shell(`input keyevent KEYCODE_${button}`);
  }
  async home() {
    this.press("HOME");
    await sleep(800);
  }
  /** Brings Chrome back as its icon does, without a new link. */
  async back() {
    this.shell(`am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER ${CHROME}/com.google.android.apps.chrome.Main`);
    await sleep(1200);
    return this.attach();
  }
  async lock() {
    this.press("SLEEP");
    await sleep(500);
  }
  async unlock() {
    this.press("WAKEUP");
    await sleep(400);
    this.shell("wm dismiss-keyguard");
    await sleep(900);
    return this.attach();
  }
  /** Has the screen go dark by itself after `seconds` without a touch, as it does on every phone. */
  dimAfter(seconds) {
    this.shell(`settings put system screen_off_timeout ${seconds * 1000}`);
  }
  /** Whether the screen is on: "Awake", "Dozing", or "Asleep". */
  awake() {
    return /mWakefulness=(\w+)/.exec(this.shell("dumpsys power"))?.[1];
  }
  /** Turns the battery saver on, as the phone does at a fifth of its charge, or off. */
  saver(on) {
    this.shell(on ? "dumpsys battery unplug; dumpsys battery set level 14; settings put global low_power 1; cmd power set-mode 1" : "cmd power set-mode 0; settings put global low_power 0; dumpsys battery reset");
    this.note("the battery saver:", this.shell("settings get global low_power").trim());
  }
  async rotate(sideways) {
    this.shell(`settings put system accelerometer_rotation 0; settings put system user_rotation ${sideways ? 1 : 0}`);
    await sleep(1800);
    const [a, b] = [Math.min(this.width, this.height), Math.max(this.width, this.height)];
    [this.width, this.height] = sideways ? [b, a] : [a, b];
    this.forgetPlace();
  }
  /** Takes the network away, as in a room without a signal, or gives it back. */
  async airplane(on) {
    this.shell(`cmd connectivity airplane-mode ${on ? "enable" : "disable"}`);
    await sleep(on ? 1000 : 4000);
  }
  /** The largest text of the phone's settings, or the usual one. */
  async largeText(on) {
    this.shell(`settings put system font_scale ${on ? "2.0" : "1.0"}`);
    await sleep(3000);
  }
  async dark(on) {
    this.shell(`cmd uimode night ${on ? "yes" : "no"}`);
    await sleep(2000);
  }
  /** Two fingers that spread, as Chrome's own gesture. */
  async pinch(scaleFactor) {
    const { innerWidth, innerHeight } = await this.view();
    await this.send("Input.synthesizePinchGesture", { x: innerWidth / 2, y: innerHeight / 2, scaleFactor, relativeSpeed: 800, gestureSourceType: "touch" });
  }
  /** Ends Chrome in the background, as the system does for want of memory: the processes of its pages alone, or all of it. */
  async killForMemory(which = "all") {
    await this.home();
    this.#drop();
    const processes = () =>
      this.shell("ps -A -o PID,NAME")
        .split("\n")
        .map((each) => each.trim().split(/\s+/))
        .filter(([, name]) => name?.startsWith(CHROME) && (which === "all" || name.includes("sandboxed")))
        .map(([id]) => id);
    const before = processes();
    const said = this.shell(`su 0 kill -9 ${before.join(" ")}`);
    await sleep(1500);
    const after = processes();
    return `${before.filter((id) => !after.includes(id)).length} of ${before.length} processes killed ${said}`;
  }
  async reload() {
    await this.send("Page.reload");
    await sleep(1500);
  }
  get target() {
    return this.#target;
  }
  close() {
    this.#drop();
  }
}
