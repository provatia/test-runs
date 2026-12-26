// STATE=<file of provatia.mjs> node drive.mjs <Browser Exam Key that the examination lists>
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const require = createRequire(new URL("../../tools/end-to-end/package.json", import.meta.url));
const { chromium, webkit } = require("@playwright/test");
// A page that a route hands over counts as one of no address, which may not ask this machine's own.
const chrome = process.env.PAGE ? { args: ["--disable-features=LocalNetworkAccessChecks"] } : { channel: "chrome" };
const [listed] = process.argv.slice(2);
const taken = process.env.EXAMINATION ?? "taken";
const PAGE = process.env.PAGE ?? "https://exams.provatia.test/candidate/";
const staff = (...given) => execFileSync(process.execPath, [fileURLToPath(new URL("../provatia.mjs", import.meta.url)), ...given], { encoding: "utf8" }).trim();
const of = (key) => createHash("sha256").update(PAGE + key).digest("hex");
const keys = { configKey: of(staff("field", taken, "config_key")), browserExamKey: of(listed) };

/** The browser's interface as SEB 3.7.2 for macOS gives it: empty strings, and the hashes `delay` milliseconds later. */
function macos({ delay, keys }) {
  const security = { configKey: "", browserExamKey: "", appVersion: "3.7.2", updateKeys: () => {} };
  globalThis.SafeExamBrowser = { version: "3.7.2", security };
  if (delay === 0) Object.assign(security, keys);
  else setTimeout(() => Object.assign(security, keys), delay);
}
const standing = (candidate) => {
  const { data } = JSON.parse(staff("get", `/v1/examinations/{${taken}}/entries?limit=100`));
  const { id, state } = data.find(({ reference }) => reference === `${taken}-${candidate}`);
  const { attempt } = JSON.parse(staff("get", `/v1/examinations/{${taken}}/entries/${id}/observation`));
  return JSON.stringify({ entry: state, attempt: attempt?.state, reason: attempt?.suspension_reason });
};
const words = (page) => page.locator("body").ariaSnapshot().then((tree) => tree.replace(/\s*\n\s*/g, " ").slice(0, 700));

let candidate = Number(process.env.AFTER ?? 0);
let harmed = 0;
const browsers = [["chrome", () => chromium.launch(chrome)], ["webkit", () => webkit.launch()]].filter(([name]) => (process.env.BROWSERS ?? "chrome webkit").includes(name));
for (const [name, open] of browsers) {
  const browser = await open();
  for (const delay of (process.env.DELAYS ?? "0 30 100 300 600").split(" ").map(Number)) {
    candidate += 1;
    console.log(`\n=== ${name} ${browser.version()}, the keys ${delay} ms after the page begins`);
    const context = await browser.newContext({ locale: "en-US", viewport: { width: 1280, height: 800 } });
    await context.addInitScript(macos, { delay, keys });
    // The mend tried on the served page: it begins once the browser has given the hashes.
    if (process.env.MENDED) {
      let begins;
      await context.route(PAGE, async (route) => {
        const response = await route.fetch();
        const body = (await response.text()).replace(/<script type="module"[^>]* src="([^"]+)"><\/script>/, (_, source) => {
          begins = source;
          return `<script type="module" src="${new URL("waits.js", PAGE)}"></script>`;
        });
        await route.fulfill({ response, body });
      });
      await context.route("**/waits.js", (route) =>
        route.fulfill({
          contentType: "text/javascript",
          body: `for (let waited = 0; waited < 5000 && globalThis.SafeExamBrowser?.security?.configKey === ""; waited += 10) await new Promise((done) => setTimeout(done, 10));\nawait import(${JSON.stringify(begins)});`,
        }),
      );
    }
    const page = await context.newPage();
    const asked = [];
    page.on("response", (response) => {
      if (/\/v1\/(entry|candidate-session|attempts)/.test(response.url()) && response.request().method() !== "OPTIONS" && !/wait=/.test(response.url()))
        asked.push(`${response.status()} ${response.request().method()} ${new URL(response.url()).pathname.replace(/att_[^/]+/, "…")}`);
    });
    try {
      await page.goto(PAGE);
      await sleep(delay + 200);
      await page.getByRole("textbox").pressSequentially(staff("code", taken, String(candidate)));
      await page.getByText("You are in").waitFor();
      staff("admit", taken);
      await page.getByRole("button", { name: "Start" }).click();
      await page.getByRole("radio").first().check();
      await sleep(1500);
      console.log(`  before: ${standing(candidate)}`);
      asked.length = 0;
      await page.reload();
      await sleep(4000);
      const after = standing(candidate);
      console.log(`  asked: ${asked.join(", ")}`);
      console.log(`  after the page was loaded again: ${after}`);
      console.log(`  it shows: ${await words(page)}`);
      await page.screenshot({ path: `${process.env.KEPT}/shots/${name}-${delay}.png` });
      if (/suspended|safe_exam_browser/.test(after)) {
        harmed += 1;
        const again = page.getByRole("button", { name: "Try again" });
        if (await again.isVisible()) {
          asked.length = 0;
          await again.click();
          await sleep(3000);
          console.log(`  Try again pressed, asked: ${asked.join(", ")}; it is ${standing(candidate)}`);
          console.log(`  it shows: ${await words(page)}`);
        }
        console.log(`  the invigilator: ${staff("resume", taken, String(candidate)).slice(0, 300)}`);
        await sleep(4000);
        console.log(`  then it shows: ${await words(page)}`);
      }
    } catch (error) {
      console.log(`  BROKE OFF: ${error.message.split("\n")[0]}; it shows ${await words(page).catch(() => "nothing")}`);
    }
    await context.close();
  }
  await browser.close();
}
console.log(`\n${harmed} of ${candidate - Number(process.env.AFTER ?? 0)} attempts were suspended by loading the page again`);
