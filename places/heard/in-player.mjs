// What NVDA says on arrival at each question of the player: at its first
// showing, on the way back, and on the way there again, in the browser that
// is open at the entry page.
// STATE=<file of provatia.mjs> node in-player.mjs <examination> <candidate> <questions> <file of the phrases> <drive.exe>
import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { Nvda } from "./readers.mjs";

const [examination, candidate, questions, file, driver] = process.argv.slice(2);
const reader = new Nvda(file, driver);
const staff = (...given) => execFileSync(process.execPath, [fileURLToPath(new URL("../provatia.mjs", import.meta.url)), ...given], { encoding: "utf8" }).trim();
const since = async (mark, wait) => (await reader.heard(mark, wait)).map((phrase) => phrase.replace(/^\S+ /, "").replace(/^\[\w+\] /, "")).join(" // ");

let mark = reader.mark();
await reader.type(staff("code", examination, candidate));
await reader.heard(mark, { quiet: 3000 });
mark = reader.mark();
staff("admit", examination);
await reader.heard(mark, { quiet: 2500 });
// Start has the last button of its page.
await reader.press("Escape");
await reader.press("Ctrl+End");
await reader.press("Shift+b");
await sleep(900);
mark = reader.mark();
await reader.act();
console.log(`  Start: ${await since(mark, { quiet: 3000 })}`);

const count = { first: { right: 0, wrong: 0, none: 0 }, again: { right: 0, wrong: 0, none: 0 } };
async function arrive(number, back, visit) {
  await reader.press("Escape");
  await reader.press("Ctrl+End");
  // Next is the last button, and Back the fourth from the end, before the list and the flag.
  for (let press = 0; press < (back ? 4 : 1); press++) await reader.press("Shift+b");
  await sleep(700);
  mark = reader.mark();
  await reader.act();
  const said = await since(mark, { quiet: 1500, most: 12_000 });
  const heard = /Question (\d+) of/.exec(said)?.[1];
  count[visit][heard === undefined ? "none" : heard === String(number) ? "right" : "wrong"] += 1;
  console.log(`  ${String(number).padStart(2)} ${visit}: ${said.slice(0, 330) || "(nothing)"}`);
  // The spoken answer begins and ends by itself.
  if (number === 6 && visit === "first") {
    mark = reader.mark();
    console.log(`     then: ${await since(mark, { quiet: 9000, most: 30_000 })}`);
  }
}
const last = Number(questions);
for (let number = 2; number <= last; number++) await arrive(number, false, "first");
for (let number = last - 1; number >= 1; number--) await arrive(number, true, "again");
for (let number = 2; number <= last; number++) await arrive(number, false, "again");
for (const [visit, { right, wrong, none }] of Object.entries(count)) console.log(`  ${visit}: ${right} said the number of the question, ${wrong} another, ${none} none`);
