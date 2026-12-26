// What the steps in a learning platform share: a picture and the tree of every
// page, a step whose failure does not end the others, people at browsers of
// their own, the kernel and the LTI tool as an operator reaches them, and a
// learner who takes a test inside the learning platform's frame.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../", import.meta.url));
const require = createRequire(`${root}tools/end-to-end/package.json`);
const { chromium, firefox, webkit } = require("@playwright/test");
export const { WORK: work, KEPT: kept } = process.env;
export const TOOL = "https://lti.provatia.test";
export const KERNEL = "https://kernel.provatia.test";
export const secret = (name) => readFileSync(`${work}/${name}.txt`, "utf8").trim();

const clock = () => new Date().toISOString().slice(11, 19);
export const say = (text) => console.log(`\n=== ${clock()} ${text}`);
export const failures = [];
process.on("unhandledRejection", (error) => console.log(`  ! nobody waited for: ${String(error?.message ?? error).split("\n")[0]}`));
let current;
let number = 0;
const nameOf = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 60);

export async function step(name, act) {
  say(name);
  try {
    return await act();
  } catch (error) {
    failures.push(name);
    console.log(`FAILED: ${name}: ${String(error.message).split("\n").slice(0, 12).join("\n   ")}`);
    if (current) await seen(current, `failed-${name}`, 25).catch(() => {});
    return undefined;
  }
}

/** Keeps a picture and the tree of `page`, and prints what the tool's frames say, or the main part of the page. */
export async function seen(page, name, lines = 45) {
  current = page;
  number += 1;
  const file = `${String(number).padStart(3, "0")}-${nameOf(name)}`;
  await page.screenshot({ path: `${kept}/shots/${file}.png` }).catch((error) => console.log(`no picture: ${error.message.split("\n")[0]}`));
  const trees = [];
  for (const frame of page.frames()) {
    const tree = await frame.locator("body").ariaSnapshot({ timeout: 3000 }).catch(() => "");
    if (tree) trees.push({ url: frame.url(), tree });
  }
  writeFileSync(`${kept}/pages/${file}.txt`, trees.map(({ url, tree }) => `# ${url}\n${tree}\n`).join("\n"));
  const told = trees.filter(({ url }) => url.startsWith(TOOL));
  const shown = told.length > 0 ? told : trees.slice(0, 1);
  console.log(`  picture ${file}`);
  for (const { url, tree } of shown) {
    console.log(`  # ${url.replace(/[A-Za-z0-9_-]{30,}/g, "…")}`);
    const all = tree.split("\n");
    console.log(all.slice(0, lines).map((line) => `  | ${line}`).join("\n") + (all.length > lines ? `\n  | … ${all.length - lines} more` : ""));
  }
}

/** A browser of its own for `key`, which trusts the authority of the run and tells what goes wrong in it. */
export async function browserOf(key, browser = "chrome", options = {}) {
  const profile = `${work}/profiles/${key}`;
  mkdirSync(profile, { recursive: true });
  const common = { viewport: { width: 1280, height: 900 }, locale: "en-US", ...options };
  let context;
  if (browser === "chrome") {
    context = await chromium.launchPersistentContext(profile, { ...common, channel: "chrome", args: ["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"] });
  } else if (browser === "firefox") {
    execFileSync("certutil", ["-d", `sql:${profile}`, "-N", "--empty-password"]);
    execFileSync("certutil", ["-d", `sql:${profile}`, "-A", "-t", "C,,", "-n", "authority-of-the-run", "-i", `${work}/authority.crt`]);
    context = await firefox.launchPersistentContext(profile, common);
  } else {
    context = await webkit.launchPersistentContext(profile, common);
  }
  const page = context.pages()[0] ?? (await context.newPage());
  page.on("pageerror", (error) => console.log(`  ! ${key}: ${error.message.slice(0, 300)}`));
  page.on("console", (message) => {
    if (message.type() === "error") console.log(`  ! ${key} console: ${message.text().slice(0, 300)}`);
  });
  page.on("requestfailed", (request) => console.log(`  ! ${key}: ${request.method()} ${request.url().slice(0, 120)} ${request.failure()?.errorText}`));
  return { page, context, browser };
}

/** A command of the installation's Compose project. */
export const installation = (args, input) => {
  try {
    return execFileSync("installation/installation.sh", ["compose", ...args], { cwd: root, input: input ?? "", encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] });
  } catch (error) {
    return `refused with ${error.status}: ${error.stdout}${error.stderr}`;
  }
};
export const kernel = async (path, { credential = "marker", method, body } = {}) => {
  const response = await fetch(`${KERNEL}${path}`, {
    method: method ?? (body ? "POST" : "GET"),
    headers: { authorization: `Bearer ${secret(credential)}`, ...(body ? { "content-type": "application/json" } : {}) },
    body: body && JSON.stringify(body),
  });
  const text = await response.text();
  if (!response.ok) throw new Error(`${path} was refused with ${response.status}: ${text}`);
  return text ? JSON.parse(text) : undefined;
};
/** Makes a delivery of the first test of the package `name`, as whoever marks does by the guide. */
export const deliver = (name, title) => {
  const [test] = JSON.parse(readFileSync(`${work}/${name}.json`, "utf8")).tests;
  return kernel("/v1/deliveries", { body: { test: test.id, test_version: test.version, title, review_policy: "responses" } });
};
export const pickDelivery = (title) => async (picker) => {
  const form = picker.locator('form:has([name="delivery"])');
  await form.getByRole("radio", { name: title }).check();
  await form.getByRole("button", { name: "Link the assessment" }).click();
};
export const pickTest = (title, { limit, policy } = {}) => async (picker) => {
  const form = picker.locator('form:has([name="test"])');
  await form.getByRole("radio", { name: title }).check();
  if (policy) await form.locator("#review-policy").selectOption(policy);
  if (limit) await form.locator('[name="attempt_limit"]').fill(String(limit));
  await form.getByRole("button", { name: "Create the assessment and link it" }).click();
};

/** Stores the package `name` of the run's directory as whoever marks does, and gives back what the kernel says of it. */
export async function store(name) {
  const response = await fetch(`${KERNEL}/v1/packages`, { method: "POST", headers: { authorization: `Bearer ${secret("marker")}`, "content-type": "application/zip" }, body: readFileSync(`${work}/${name}.zip`) });
  const text = await response.text();
  if (!response.ok) throw new Error(`the package ${name} was refused with ${response.status}: ${text}`);
  return JSON.parse(text);
}
/** The deliveries of Planets in which somebody has a result: a choice that the learning platform refused leaves one in which nobody has. */
export async function planetsTaken() {
  const [test] = JSON.parse(readFileSync(`${work}/planets.json`, "utf8")).tests;
  const { data } = await kernel(`/v1/deliveries?test=${test.id}`);
  const taken = [];
  for (const delivery of data) {
    const { length } = (await kernel(`/v1/deliveries/${delivery.id}/results`)).data;
    console.log(`  the delivery ${delivery.id} "${delivery.title}", ${delivery.state}, has ${length} results`);
    if (length > 0) taken.push(delivery.id);
  }
  return taken;
}
/** Corrects the key of the largest planet in each of the `deliveries`, and scores every attempt again. */
export async function correctKey(deliveries) {
  const { items } = await store("planets-corrected");
  const item = items.find(({ qti_identifier }) => qti_identifier === "largest-planet");
  for (const id of deliveries) {
    const told = await kernel(`/v1/deliveries/${id}/rescoring`, { body: { item: item.id, version: item.version } });
    console.log(`  ${id}: ${JSON.stringify(told.replacements)} ${JSON.stringify(told.rescoring)}`);
  }
}
/** Annuls the largest planet in each of the `deliveries`. A version of the test whose item declares its highest score comes first, since the one delivered declares none. */
export async function annulLargest(deliveries) {
  const { tests, items } = await store("planets-annullable");
  const item = items.find(({ qti_identifier }) => qti_identifier === "largest-planet");
  for (const id of deliveries) {
    console.log(`  ${id} before: ${JSON.stringify(await kernel(`/v1/deliveries/${id}/annulments/${item.id}`).catch((error) => error.message))}`);
    const told = await kernel(`/v1/deliveries/${id}/rescoring`, { body: { test_version: tests[0].version } });
    console.log(`  ${id} by the version ${tests[0].version} of the test: ${JSON.stringify(told.rescoring)}`);
    const annulled = await kernel(`/v1/deliveries/${id}/rescoring`, { body: { item: item.id, annulled: true } });
    console.log(`  ${id} annulled: ${JSON.stringify(annulled.rescoring)}`);
  }
}

/** The frame of the page, or the page itself, that shows the tool. */
export async function toolFrame(page, seconds = 20) {
  current = page;
  const until = Date.now() + seconds * 1000;
  while (Date.now() < until) {
    const found = page.frames().filter((frame) => frame.url().startsWith(TOOL)).at(-1);
    if (found && (await found.locator("provatia-player, main").count().catch(() => 0)) > 0) return found;
    await sleep(200);
  }
  throw new Error(`the tool did not show within ${seconds} s; the frames are ${page.frames().map((frame) => frame.url().slice(0, 100)).join(", ")}`);
}
export async function choose(frame, prompt, identifier) {
  await frame.getByText(prompt, { exact: true }).waitFor({ timeout: 15_000 });
  await frame.locator(`[data-choice-identifier="${identifier}"]`).click();
}
export const next = (frame) => frame.locator('[part="next"]').click();
export async function endTest(frame, page, name) {
  const ends = frame.getByRole("button", { name: /^End the (test|examination)$/ });
  if ((await ends.count()) === 0) await frame.getByRole("button", { name: "Review", exact: true }).click();
  await sleep(800);
  await seen(page, `${name} before the end`, 30);
  await ends.first().click();
  const over = frame.getByText("All your answers are saved.");
  // It ends at once where every question is answered, and asks where one is not.
  const at = Date.now();
  while (!(await over.isVisible()) && Date.now() < at + 20_000) {
    if (Date.now() > at + 1500 && (await ends.count()) > 0) await ends.last().click({ timeout: 2000 }).catch(() => {});
    await sleep(300);
  }
  await over.waitFor({ timeout: 5000 });
}
/** Takes content/planets with `right` answers right. */
export async function takePlanets(page, right, name) {
  const frame = await toolFrame(page);
  const asked = [
    ["Which planet is known as the red planet?", "ChoiceB"],
    ["Which planet is the largest?", "ChoiceC"],
    ["Which planet is called the morning star?", "ChoiceA"],
  ];
  for (const [index, [prompt, correct]] of asked.entries()) {
    await frame.getByText(prompt, { exact: true }).waitFor({ timeout: 15_000 });
    if (index === 0) await seen(page, `${name} first question`, 40);
    await frame.locator(`[data-choice-identifier="${index < right ? correct : correct === "ChoiceA" ? "ChoiceB" : "ChoiceA"}"]`).click();
    if (index < asked.length - 1) await next(frame);
  }
  await endTest(frame, page, name);
  await seen(page, `${name} ended`, 40);
}
/** Takes content/examination, whose essay and drawing a person marks. */
export async function takeMars(page, name) {
  const frame = await toolFrame(page);
  await choose(frame, "How many moons does Mars have?", "ChoiceB");
  await seen(page, `${name} first question`, 60);
  await next(frame);
  await choose(frame, "Which moon of Mars is larger?", "ChoiceA");
  await next(frame);
  await sleep(1000);
  await frame.locator("textarea, [contenteditable='true']").first().fill("Iron oxide covers its surface, which rusted when there was water.");
  await seen(page, `${name} essay`, 40);
  await next(frame);
  await sleep(800);
  const [chooser] = await Promise.all([page.waitForEvent("filechooser", { timeout: 15_000 }), frame.getByRole("button", { name: "Choose a file" }).click({ timeout: 15_000 })]);
  await chooser.setFiles({ name: "drawing.png", mimeType: "image/png", buffer: readFileSync(`${root}content/planets/images/mars.png`) });
  await sleep(2000);
  await seen(page, `${name} drawing`, 40);
  await endTest(frame, page, name);
  await seen(page, `${name} ended`, 40);
}
