// The hands and the ears of a person who hears the screen: VoiceOver on macOS
// and NVDA on Windows, operated by keys alone. Each keeps, by time, what its
// reader said.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));

class Reader {
  /** How many phrases were said so far. */
  mark() {
    return this.phrases().length;
  }
  /**
   * What is said from `mark` on, once nothing was for `quiet` milliseconds,
   * or once `most` have passed.
   */
  async heard(mark, { quiet = 1500, most = 20_000 } = {}) {
    const began = Date.now();
    let count = -1;
    let changed = began;
    for (;;) {
      const now = this.mark();
      if (now !== count) {
        count = now;
        changed = Date.now();
      }
      if (Date.now() - changed > quiet || Date.now() - began > most) return this.phrases().slice(mark);
      await sleep(60);
    }
  }
}

/** VoiceOver, started with the preferences of Guidepup, whose phrases listen.js writes to `file`. */
export class VoiceOver extends Reader {
  name = "VoiceOver";
  #file;
  #voiceOver;
  constructor(file) {
    super();
    this.#file = file;
  }
  async start() {
    const require = createRequire(`${root}packages/player/package.json`);
    this.#voiceOver = require("@guidepup/guidepup").voiceOver;
    await this.#voiceOver.start();
    const listener = spawn("osascript", ["-l", "JavaScript", `${root}places/macos/listen.js`, this.#file], { stdio: "inherit" });
    process.on("exit", () => listener.kill());
    await sleep(1500);
  }
  async stop() {
    await this.#voiceOver.stop();
  }
  phrases() {
    return existsSync(this.#file) ? readFileSync(this.#file, "utf8").split("\n").filter(Boolean) : [];
  }
  press(key) {
    return this.#voiceOver.press(key, { capture: false });
  }
  type(text) {
    return this.#voiceOver.type(text, { capture: false });
  }
  /** Moves to the item after this one. */
  next() {
    return this.press("Control+Option+ArrowRight");
  }
  /** Moves on towards a control: VoiceOver goes item by item. */
  jump() {
    return this.next();
  }
  /** Presses what the reader stands on. */
  act() {
    return this.press("Control+Option+Space");
  }
  /** Into the page, at its start. */
  async top() {
    await this.press("Control+Option+Home");
  }
  picture(path) {
    execFileSync("screencapture", ["-x", path]);
  }
}

/** NVDA, which speaks through nvda/heard.py into `file`, with the keys of drive.exe. */
export class Nvda extends Reader {
  name = "NVDA";
  #file;
  #drive;
  constructor(file, drive) {
    super();
    this.#file = file;
    this.#drive = drive;
  }
  async start() {}
  async stop() {}
  phrases() {
    return existsSync(this.#file) ? readFileSync(this.#file, "utf8").split("\n").filter(Boolean) : [];
  }
  #keys(...keys) {
    execFileSync(this.#drive, ["keys", ...keys], { stdio: "ignore" });
  }
  async press(key) {
    this.#keys(key.replace("Arrow", "").replace("Control", "Ctrl"));
  }
  /** Types by the keys of a keyboard, as only those are heard as typed. */
  async type(text) {
    const names = { " ": "Space", "-": "Minus", ".": "Period", ":": "Shift+Semicolon", "\\": "Backslash" };
    this.#keys(...[...text].map((letter) => names[letter] ?? (/[A-Z]/.test(letter) ? `Shift+${letter}` : letter)));
  }
  async next() {
    this.#keys("Down");
  }
  /** Skips to the next control of its kind, by the letter for it. */
  async jump(control) {
    this.#keys({ button: "b", radio: "r", edit: "e", list: "c", heading: "h" }[control]);
  }
  async act() {
    this.#keys("Enter");
  }
  async top() {
    this.#keys("Ctrl+Home");
  }
  picture(path) {
    execFileSync(this.#drive, ["shot", path], { stdio: "ignore" });
  }
}
