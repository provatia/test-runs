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

/** NVDA, whose log at `file` holds what it says, with the keys of drive.exe. */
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
    const lines = existsSync(this.#file) ? readFileSync(this.#file, "utf8").split(/\r?\n/) : [];
    const said = [];
    for (const [index, line] of lines.entries()) {
      if (!line.startsWith("Speaking [")) continue;
      const at = /\((\d\d:\d\d:\d\d\.\d+)\)/.exec(lines[index - 1] ?? "")?.[1] ?? "";
      // The sequence is written as Python writes a list: its texts are quoted.
      const texts = [...line.matchAll(/'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"/g)]
        .filter((match) => !/LangChangeCommand \($/.test(line.slice(0, match.index)))
        .map((match) => (match[1] ?? match[2]).replace(/\\(.)/g, "$1").trim())
        .filter(Boolean);
      const languages = [...line.matchAll(/LangChangeCommand \('([^']+)'\)/g)].map((match) => match[1]);
      if (texts.length > 0) said.push(`${at} ${texts.join(" | ")}${languages.length > 0 ? `  [${[...new Set(languages)].join(", ")}]` : ""}`);
    }
    return said;
  }
  #keys(...keys) {
    execFileSync(this.#drive, ["keys", ...keys], { stdio: "ignore" });
  }
  async press(key) {
    this.#keys(key.replace("Arrow", "").replace("Control", "Ctrl"));
  }
  async type(text) {
    execFileSync(this.#drive, ["type", text], { stdio: "ignore" });
  }
  async next() {
    this.#keys("Down");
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
