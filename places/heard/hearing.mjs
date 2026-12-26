// What a heard run does with its reader: it acts, tells what is said by
// itself, and goes on from thing to thing, which tells what each is called.
import { mkdirSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

export function hearing(reader, { kept, label }) {
  const isNvda = reader.name === "NVDA";
  const clock = () => new Date().toISOString().slice(11, 19);
  mkdirSync(`${kept}/shots`, { recursive: true });
  let pictures = 0;
  function picture(name) {
    pictures += 1;
    const path = `${kept}/shots/${label}-${String(pictures).padStart(2, "0")}-${name}.png`;
    try {
      reader.picture(path);
    } catch (error) {
      console.log(`  no picture: ${error.message.split("\n")[0]}`);
    }
  }
  const say = (text) => console.log(`\n=== ${clock()} ${label}: ${text}`);
  const tell = (phrases, sign = "  «") => {
    for (const phrase of phrases) console.log(`${sign} ${phrase}`);
    if (phrases.length === 0) console.log(`${sign} (nothing)`);
  };

  /** Does `act`, and tells what is said after it until it is quiet. */
  async function after(name, act, { quiet = 2500, most = 25_000, until } = {}) {
    say(name);
    const mark = reader.mark();
    await act();
    const phrases = await reader.heard(mark, { quiet, most, until });
    tell(phrases);
    picture(name.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 40));
    return phrases;
  }

  /** Goes on by `on` until `stop` is said, nothing follows, or `most` times, and tells each. */
  async function walk(stop, most = 70, on = () => reader.next()) {
    let silent = 0;
    let last = "";
    for (let count = 1; count <= most; count++) {
      const mark = reader.mark();
      await on();
      const phrases = await reader.heard(mark, { quiet: isNvda ? 250 : 450, most: isNvda ? 12_000 : 6000 });
      const said = phrases.map((phrase) => phrase.replace(/^\S+ /, ""));
      const text = said.join(" // ");
      console.log(`  ${String(count).padStart(2)} ${text || "(nothing)"}`);
      // What is cut off is the thing before this one.
      const whole = said.filter((phrase) => !phrase.startsWith("… cut off")).join(" // ");
      silent = whole === "" || whole === last ? silent + 1 : 0;
      last = whole;
      if (stop?.test(text)) return text;
      // NVDA says so where no other control of the kind follows.
      if (silent >= 4 || /\bno next\b|\b(tak|tidak) ada\b.*berikutnya|berikutnya tidak ada/i.test(text)) return undefined;
    }
    return undefined;
  }

  /** Goes to the control that says `what`, by the keys that skip to controls of its kind. */
  async function reach(what, control = "button", most = 60) {
    const found = await walk(what, most, () => reader.jump(control));
    if (found === undefined) console.log(`  NOT REACHED: ${what}`);
    return found !== undefined;
  }

  return { say, after, walk, reach, picture, sleep };
}
