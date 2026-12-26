// What an iPhone shows of the pages by `simctl` alone, which drives every
// system that a simulator has: the plain page, the entry page, and a slip.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";

import { asStaff, publish, sleep, WORK } from "./staff.mjs";
import { ENTRY, PLAIN, usual } from "./steps.mjs";

const udid = readFileSync(`${WORK}/udid`, "utf8").trim();
const pictures = `${WORK}/pictures`;
mkdirSync(pictures, { recursive: true });
const simctl = (...rest) => execFileSync("xcrun", ["simctl", ...rest], { encoding: "utf8" });
const examination = await publish(usual());
const [{ code, entry }] = examination.entries;
for (const [name, url, seconds] of [["plain", PLAIN, 25], ["entry", ENTRY, 12], ["slip", `${ENTRY}#${code}`, 20]]) {
  simctl("openurl", udid, url);
  await sleep(seconds * 1000);
  simctl("io", udid, "screenshot", `${pictures}/old-${name}.png`);
  console.log(name, "opened");
}
const seen = await asStaff("GET", `/v1/examinations/${examination.id}/entries/${entry}/observation`).catch(String);
console.log("the platform holds the entry as", seen?.state ?? seen);
