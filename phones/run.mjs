// Runs scenarios on one phone, or in a browser of Playwright beside them:
//   run.mjs <android|iphone|chromium|firefox|webkit> <scenario>…
// Each stands in scenarios/, and one that fails keeps none of the others.
import { existsSync, readFileSync, readdirSync } from "node:fs";

import { Android } from "./android.mjs";
import { IPhone } from "./iphone.mjs";
import { AndroidKeyboard, IPhoneKeyboard } from "./keyboards.mjs";
import { WORK } from "./staff.mjs";
import { PLAIN } from "./steps.mjs";

const [kind, ...names] = process.argv.slice(2);
const pictures = process.env.PHONES_PICTURES ?? `${WORK}/pictures`;
let phone;
if (kind === "iphone") {
  const wda = readdirSync("/tmp/wda", { recursive: true }).find((path) => String(path).endsWith("Runner.app"));
  phone = new IPhone({
    pictures,
    udid: readFileSync(`${WORK}/udid`, "utf8").trim(),
    version: (process.env.PHONES_RUNTIME ?? "iOS-26-5").replace(/^iOS-/, "").replace("-", "."),
    wda: `/tmp/wda/${wda}`,
  });
  phone.keyboard = new IPhoneKeyboard();
} else if (kind !== "android") {
  const { Browser, PlainKeyboard } = await import("./browser.mjs");
  phone = new Browser({ pictures, engine: kind });
  phone.keyboard = new PlainKeyboard();
} else {
  phone = new Android({ pictures });
  phone.keyboard = new AndroidKeyboard(phone);
}
let failed = 0;
try {
  await phone.start();
  if (kind === "android") {
    await phone.open(PLAIN);
    await phone.shot("0-plain");
    await phone.tap("#entry");
    await new Promise((resolve) => setTimeout(resolve, 4000));
    await phone.shot("0-keyboard");
    await phone.keyboard.learn();
    phone.shell(`input tap ${phone.keyboard.key("face").map(Math.round).join(" ")}`);
    await new Promise((resolve) => setTimeout(resolve, 800));
    await phone.shot("0-numbers");
    await phone.hideKeyboard();
  }
} catch (error) {
  console.log(`the phone did not start: ${error}`);
  await phone.shot("not-started").catch(() => {});
  process.exit(1);
}
/** The minutes that one scenario may take, and all of them together. */
const EACH = Number(process.env.PHONES_EACH ?? 9);
const ALL = Number(process.env.PHONES_ALL ?? 300);
const end = Date.now() + ALL * 60_000;

/** Runs `scenario`, which reaches the phone no more once its time is over. */
async function run(scenario) {
  let isOver = false;
  let timer;
  const reached = new Proxy(phone, {
    get(target, key) {
      if (isOver) throw new Error("the time of the scenario is over");
      const value = Reflect.get(target, key, target);
      return typeof value === "function" ? value.bind(target) : value;
    },
    set: (target, key, value) => Reflect.set(target, key, value, target),
  });
  try {
    await Promise.race([
      scenario(reached),
      new Promise((_, reject) => {
        timer = setTimeout(() => {
          isOver = true;
          reject(new Error(`not done after ${EACH} minutes`));
        }, EACH * 60_000);
      }),
    ]);
  } finally {
    isOver = true;
    clearTimeout(timer);
  }
}

for (const name of names) {
  const path = new URL(`scenarios/${name}.mjs`, import.meta.url);
  if (!existsSync(path)) {
    console.log(`no scenario ${name}`);
    failed += 1;
    continue;
  }
  const module = await import(path);
  for (const [part, scenario] of Object.entries(module)) {
    if (process.env.PHONES_ONLY && !new RegExp(process.env.PHONES_ONLY).test(part)) continue;
    if (process.env.PHONES_BUT && new RegExp(process.env.PHONES_BUT).test(part)) continue;
    if (Date.now() > end) {
      console.log(`\n== ${name}: ${part} left out, as ${ALL} minutes are over`);
      continue;
    }
    phone.prefix = `${part}-`;
    phone.begun = Date.now();
    console.log(`\n== ${name}: ${part} at ${new Date().toISOString()}`);
    try {
      await run(scenario);
      phone.note("done");
    } catch (error) {
      failed += 1;
      phone.note(`FAILED ${error.stack ?? error}`);
      await phone.shot("failed").catch(() => {});
      await Promise.race([
        phone.words(500).then((words) => phone.note(`the page says: ${words.replace(/\n/g, " / ")}`), () => {}),
        new Promise((resolve) => setTimeout(resolve, 20_000)),
      ]);
    }
  }
}
await phone.close();
console.log(`\n${failed} failed`);
process.exit(failed > 0 ? 1 : 0);
