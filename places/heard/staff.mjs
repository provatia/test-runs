// An author who writes a question and an invigilator who lets candidates in,
// as somebody does who hears the screen, in the browser that is open at the
// staff's sign-in: what is said on arrival, item by item, and by itself.
// With ONLY=author or ONLY=invigilator, one of the two.
// STATE=<file of provatia.mjs> node staff.mjs <voiceover|nvda> <en|id> <examination> <file of the phrases> [<drive.exe>]
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { hearing } from "./hearing.mjs";
import { Nvda, VoiceOver } from "./readers.mjs";

const [kind, language, examination, file, driver] = process.argv.slice(2);
const isNvda = kind === "nvda";
const reader = isNvda ? new Nvda(file, driver) : new VoiceOver(file);
const { say, after, walk, reach } = hearing(reader, { kept: process.env.KEPT, label: process.env.LABEL ?? `staff-${kind}-${language}` });
const staff = (...given) => execFileSync(process.execPath, [fileURLToPath(new URL("../provatia.mjs", import.meta.url)), ...given], { encoding: "utf8" }).trim();
const { address, examinations } = JSON.parse(readFileSync(process.env.STATE, "utf8"));

// The words of the pages, as their own files have them.
const locales = new URL("../../packages/staff-interface/src/locales/", import.meta.url);
const [ofAll, itemBank, question, invigilation, formula, markup] = await Promise.all(
  ["", "item-bank/", "question/", "examinations/", "formula-editor/", "text-editor/"].map(async (part) => {
    const module = await import(new URL(`${part}${language === "id" ? "indonesian" : "english"}.ts`, locales));
    return module.ENGLISH ?? module.INDONESIAN;
  }),
);
const words = invigilation.invigilation;
const said = (text) => new RegExp(text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "i");
const [first, second, third] = examinations[examination].entries;

/** From field to field until `what` is said. */
async function to(what, most = 40) {
  const found = await walk(what, most, () => reader.field());
  if (found === undefined) console.log(`  NOT REACHED: ${what}`);
  return found !== undefined;
}
/** To the top of the page, reading it and no longer filling it in. */
const top = () => reader.top();
async function follow(link, name, options) {
  await top();
  if (await reach(said(link), "link")) await after(name, () => reader.act(), options);
}

await reader.start();
try {
  await after("the sign-in, as it loads", () => reader.reload(), { quiet: 4000 });
  await after("the email address typed, and on", async () => {
    await reader.type(address);
    await reader.press("Tab");
  });
  await after("the password typed, and Enter", async () => {
    await reader.type("lima belas huruf saja");
    await reader.press("Enter");
  }, { quiet: 4000 });
  await after("a wrong code", () => reader.type("000000"), { quiet: 5000 });
  await after("the password again", async () => {
    await reader.type("lima belas huruf saja");
    await reader.press("Enter");
  }, { quiet: 4000 });
  await after("the right code", () => reader.type(staff("authenticator")), { quiet: 5000 });
  await walk(undefined, 25);
  if (process.env.ONLY !== "invigilator") await author();
  if (process.env.ONLY !== "author") await invigilator();
} catch (error) {
  console.log(`BROKE OFF: ${error.stack}`);
  process.exitCode = 1;
} finally {
  await reader.stop();
}

async function author() {
  await follow(ofAll.areas.itemBank, "to the questions", { quiet: 4000 });
  await walk(undefined, 30);
  await follow(itemBank.itemBank.newQuestion, "a new question", { quiet: 4000 });
  await walk(said(question.save), 90);
  await top();
  say("from field to field");
  const text = new RegExp(`${question.text}.*(edit|text|teks|sunting)|(edit|text).*${question.text}`, "i");
  if (await to(text)) {
    await after("the question typed", () => reader.type("Which planet is red?"));
    await after("one word chosen", async () => {
      await reader.press(isNvda ? "Control+Shift+ArrowLeft" : "Option+Shift+ArrowLeft");
    });
    await after("made bold by its keys", () => reader.press(isNvda ? "Control+b" : "Command+b"));
    await after("the end of the line", () => reader.press(isNvda ? "End" : "Command+ArrowRight"));
  }
  await top();
  if (await reach(said(markup.insert), "button")) {
    const offered = await after("what can be inserted", () => reader.act(), { quiet: 2500 });
    if (!offered.some((phrase) => said(markup.formula).test(phrase))) await to(said(markup.formula), 12);
    await after("the formula editor opened", () => reader.act(), { quiet: 3500 });
    await after("a formula typed", () => reader.type("x^2"));
    await walk(said(formula.done), 40, () => reader.field());
    await after("the formula put in the text", () => (isNvda ? reader.press("Enter") : reader.act()), { quiet: 3500 });
  }
  await top();
  for (const [index, option] of ["Venus", "Mars", "Jupiter"].entries()) {
    const label = question.option(index + 1).replace(/[()]/g, "\\$&");
    // The mark of the right one says the option's name too.
    const its = new RegExp(`${label}(?! (is right|benar))`, "i");
    if (await to(its)) await after(`option ${index + 1} typed`, () => reader.type(option));
  }
  if (await to(said(question.save))) await after("saved, though none is right", () => (isNvda ? reader.press("Enter") : reader.act()), { quiet: 4000 });
  await walk(said(question.missing.right), 12);
  // By the key for links: on the line that says it, Enter meets the bullet.
  await top();
  await reach(said(question.missing.right), "link");
  await after("the link to what is missing", () => reader.act(), { quiet: 3500 });
  await after("the second is right", () => reader.press("ArrowDown"), { quiet: 2500 });
  await after("marked, if it was not", () => reader.press("Space"), { quiet: 2500 });
  if (await to(said(question.preview))) {
    await after("the preview", () => (isNvda ? reader.press("Enter") : reader.act()), { quiet: 5000 });
    await walk(said(question.back), 40);
    await top();
    if (await reach(said(question.back), "link")) await after("back to the question", () => reader.act(), { quiet: 4000 });
  }
  await top();
  if (await reach(said(question.save))) await after("the question saved", () => reader.act(), { quiet: 6000 });
  await walk(undefined, 30);
}

async function invigilator() {
  await follow(ofAll.areas.examinations, "to the examinations", { quiet: 4000 });
  await follow(examination, "the examination", { quiet: 4000 });
  await walk(undefined, 40);
  await follow(words.title, "to its invigilation", { quiet: 4000 });
  await walk(undefined, 30);
  await after("a candidate comes", async () => console.log(`  ${staff("enter", examination, "1")}`), { quiet: 8000, most: 30_000 });
  await top();
  await walk(said(words.forCandidate(words.admit, first.name, first.reference)), 30);
  await after("admitted", () => reader.act(), { quiet: 5000 });
  await after("two more come", async () => {
    console.log(`  ${staff("enter", examination, "2")}`);
    await sleep(6000);
    console.log(`  ${staff("enter", examination, "3")}`);
  }, { quiet: 9000, most: 40_000 });
  await top();
  if (await reach(said(words.forCandidate(words.refuse, second.name, second.reference)))) await after("the second refused", () => reader.act(), { quiet: 5000 });
  await top();
  if (await reach(said(words.forCandidate(words.admit, third.name, third.reference)))) await after("the third admitted", () => reader.act(), { quiet: 5000 });
  await after("the first begins", async () => console.log(`  ${staff("begin", examination, "1")}`), { quiet: 8000, most: 20_000 });
  await top();
  if (await reach(said(words.wholeRoom))) {
    await after("what is done for the whole room", () => reader.act(), { quiet: 3500 });
    await walk(undefined, 12);
    await reader.press("Escape");
  }
  await top();
  await walk(undefined, 45);
  await top();
  if (await reach(said(first.name), "link")) {
    await after("the page of the first", () => reader.act(), { quiet: 4000 });
    await walk(undefined, 45);
    await top();
    if (await reach(said(words.pause))) await after("paused", () => reader.act(), { quiet: 5000 });
    await top();
    if (await reach(said(words.resume))) await after("resumed", () => reader.act(), { quiet: 5000 });
    await top();
    if (await reach(said(words.moreTime))) {
      await after("more time opened", () => reader.act(), { quiet: 3500 });
      await walk(undefined, 5, () => reader.field());
      await after("closed by Escape", () => reader.press("Escape"));
    }
    await top();
    if (await reach(said(words.end))) {
      await after("the end asked for", () => reader.act(), { quiet: 4000 });
      await walk(undefined, 14);
      await after("closed by Escape", () => reader.press("Escape"));
    }
  }
}
