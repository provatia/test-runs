// Every interaction as NVDA tells of it: goes through the test `every`, whose
// questions are those of the sample test after three of its own, and presses
// at each the keys that give an answer, as the suite of the player does it
// with VoiceOver. Tells what is said on arrival, and after each key.
// STATE=<file of provatia.mjs> node every.mjs <examination> <candidate> <file of the phrases> <drive.exe>
import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { hearing } from "./hearing.mjs";
import { Nvda } from "./readers.mjs";

const [examination, candidate, file, driver] = process.argv.slice(2);
const reader = new Nvda(file, driver);
const staff = (...given) => execFileSync(process.execPath, [fileURLToPath(new URL("../provatia.mjs", import.meta.url)), ...given], { encoding: "utf8" }).trim();
const { after, reach, say, picture } = hearing(reader, { kept: process.env.KEPT, label: "every" });
/** Letters are typed; the rest are keys. */
const KEYS = {
  "2 a sound that starts by itself": "Tab Tab Tab Space",
  "4 choice": "Tab Space Tab Shift+Tab",
  "5 order": "Tab Tab Space Shift+Tab Shift+Tab",
  "6 associate": "Tab Space Tab Space Tab Tab Tab Space",
  "7 match": "Tab Space Tab Shift+Tab",
  "8 gap match": "Tab Space Tab Tab Tab Space Tab Shift+Tab Space",
  "9 inline choice": "Tab Down Tab Shift+Tab",
  "10 text entry": "Tab 7 Tab Shift+Tab",
  "11 extended text": "Tab R Tab Shift+Tab",
  "12 hottext": "Tab Space Tab Shift+Tab",
  "13 hotspot": "Tab Down Tab Shift+Tab",
  "14 select point": "Tab Right Shift+Right Enter Tab Shift+Tab Enter",
  "15 graphic order": "Tab Space Tab Shift+Tab",
  "16 graphic associate": "Tab Space Tab Tab Space Tab",
  "17 graphic gap match": "Tab Space Tab Tab Tab Space Tab Shift+Tab",
  "18 position object": "Tab Shift+Down Enter Tab",
  "19 slider": "Tab Right Tab Shift+Tab",
  "20 drawing": "Tab Space Shift+Right Space Tab Enter",
  "21 upload": "Tab",
  "22 media": "Tab Space Tab Shift+Tab",
  "23 end attempt": "Tab Space Tab Enter",
  "24 portable custom": "Tab 2 Tab Shift+Tab",
};
const LETTER = /^[0-9A-Z]$/;

await after("the code typed", () => reader.type(staff("code", examination, candidate)), { quiet: 3000 });
staff("admit", examination);
await after("admitted", async () => {}, { quiet: 3000 });
await reader.top();
await reach(/\bStart\b/);
await after("Start pressed", () => reader.act(), { quiet: 3000 });
for (let number = 1; number <= 24; number++) {
  const [name, keys] = Object.entries(KEYS).find(([key]) => key.startsWith(`${number} `)) ?? [`${number}`, ""];
  if (number > 1) {
    // From the end of the page back to its last button, which is Next.
    await reader.press("Escape");
    await reader.press("Ctrl+End");
    await reader.press("Shift+b");
    await sleep(900);
    await after(`question ${name}`, () => reader.act(), { quiet: 1300, most: 9000 });
  }
  // The spoken answer begins and ends by itself, and is saved before the next question.
  if (number === 3) await after("the recording, left to itself", async () => {}, { quiet: 9000, most: 40_000 });
  for (const key of keys.split(" ").filter(Boolean)) {
    const mark = reader.mark();
    await (LETTER.test(key) ? reader.type(key) : reader.press(key));
    const said = (await reader.heard(mark, { quiet: 500, most: 7000 })).map((phrase) => phrase.replace(/^\S+ /, ""));
    console.log(`  ${key.padEnd(12)}${said.join(" // ").slice(0, 420) || "(nothing)"}`);
  }
  picture(`question-${number}`);
}
say("what the platform holds");
