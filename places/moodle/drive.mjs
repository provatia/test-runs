// Goes through Moodle's pages as its administrator, a teacher, and learners
// do, with the LTI tool of the installation of run.sh, and writes down what
// each reads: a picture of every step, and the tree of the page and of each of
// its frames as assistive technology gets it. A step that fails is told, and
// the next one goes on.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const require = createRequire(`${root}tools/end-to-end/package.json`);
const { chromium, firefox, webkit } = require("@playwright/test");
const { WORK: work, KEPT: kept } = process.env;
const MOODLE = "https://moodle.campus.test";
const TOOL = "https://lti.provatia.test";
const KERNEL = "https://kernel.provatia.test";
const PASSWORDS = { admin: "Kampus-2026!", tari: "Pengajar-2026!", budi: "Pelajar-2026!", citra: "Pelajar-2026!" };
const secret = (name) => readFileSync(`${work}/${name}.txt`, "utf8").trim();

const clock = () => new Date().toISOString().slice(11, 19);
const say = (text) => console.log(`\n=== ${clock()} ${text}`);
const failures = [];
async function step(name, act) {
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

process.on("unhandledRejection", (error) => console.log(`  ! nobody waited for: ${String(error?.message ?? error).split("\n")[0]}`));
let current;
let number = 0;
const nameOf = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 60);
/** Keeps a picture and the tree of `page`, and prints what the tool's frames say, or the main part of the page. */
async function seen(page, name, lines = 45) {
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

/** Signs in, again where Moodle refuses it, as it does now and then on the first page of a browser. */
async function signIn(page, name) {
  for (let turn = 1; ; turn += 1) {
    await page.goto(`${MOODLE}/login/index.php`, { waitUntil: "networkidle" });
    await page.locator("#username").fill(name);
    await page.locator("#password").fill(PASSWORDS[name]);
    await page.locator("#loginbtn").click();
    const left = await page.waitForURL((url) => !url.pathname.startsWith("/login/"), { timeout: 15_000 }).then(() => true, () => false);
    if (left) break;
    console.log(`  Moodle refuses ${name}: ${(await page.locator(".alert, #loginerrormessage").allInnerTexts()).join(" / ")}`);
    if (turn === 4) throw new Error(`${name} cannot sign in`);
  }
  await page.waitForLoadState("load");
}

const people = {};
/** A person at a browser of their own, signed in to Moodle. */
async function person(name, browser = "chrome", options = {}) {
  const key = `${name}-${browser}`;
  if (people[key]) return people[key];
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
  await signIn(page, name);
  // A tour of Moodle for somebody new covers the page.
  await page.locator('[data-role="end"]').first().click({ timeout: 2500 }).catch(() => {});
  console.log(`  ${key} is signed in, ${context.browser()?.version() ?? ""}`);
  people[key] = { page, context, name, browser };
  return people[key];
}

const installation = (args, input) => {
  try {
    return execFileSync("installation/installation.sh", ["compose", ...args], { cwd: root, input: input ?? "", encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] });
  } catch (error) {
    return `refused with ${error.status}: ${error.stdout}${error.stderr}`;
  }
};
const sql = (query) =>
  execFileSync("docker", ["exec", "moodle-db", "psql", "--username=moodle", "--dbname=moodle", "--tuples-only", "--no-align", "--field-separator= | ", "--command", query], { encoding: "utf8" }).trim();
const kernel = async (path, { credential = "marker", method, body } = {}) => {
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
const deliver = (name, title) => {
  const [test] = JSON.parse(readFileSync(`${work}/${name}.json`, "utf8")).tests;
  return kernel("/v1/deliveries", { body: { test: test.id, test_version: test.version, title, review_policy: "responses" } });
};
const pickDelivery = (title) => async (picker) => {
  const form = picker.locator('form:has([name="delivery"])');
  await form.getByRole("radio", { name: title }).check();
  await form.getByRole("button", { name: "Link the assessment" }).click();
};
/** Moodle's grades of the course's activities, as its database holds them. */
const grades = () =>
  sql(
    "SELECT i.itemname, i.grademax, u.username, g.rawgrade, g.finalgrade, g.feedback FROM mdl_grade_items i LEFT JOIN mdl_grade_grades g ON g.itemid = i.id LEFT JOIN mdl_user u ON u.id = g.userid WHERE i.itemtype <> 'course' ORDER BY i.id, u.username",
  );
async function untilGrades(expected, seconds = 90) {
  const until = Date.now() + seconds * 1000;
  let held = "";
  while (Date.now() < until) {
    held = grades();
    if (expected.test(held)) break;
    await sleep(1000);
  }
  console.log(`  the grades after ${Math.round((seconds * 1000 - (until - Date.now())) / 1000)} s:\n${held.replace(/^/gm, "    ")}`);
  if (!expected.test(held)) throw new Error(`the grades do not hold ${expected}`);
}

/** The frame of the page, or the page itself, that shows the tool. */
async function toolFrame(page, seconds = 20) {
  const until = Date.now() + seconds * 1000;
  while (Date.now() < until) {
    const found = page.frames().filter((frame) => frame.url().startsWith(TOOL)).at(-1);
    if (found && (await found.locator("provatia-player, main").count().catch(() => 0)) > 0) return found;
    await sleep(200);
  }
  throw new Error(`the tool did not show within ${seconds} s; the frames are ${page.frames().map((frame) => frame.url().slice(0, 100)).join(", ")}`);
}
async function choose(frame, prompt, identifier) {
  await frame.getByText(prompt, { exact: true }).waitFor({ timeout: 15_000 });
  await frame.locator(`[data-choice-identifier="${identifier}"]`).click();
}
const next = (frame) => frame.locator('[part="next"]').click();
async function endTest(frame, page, name) {
  const ends = frame.getByRole("button", { name: /^End the (test|examination)$/ });
  if ((await ends.count()) === 0) await frame.getByRole("button", { name: "Review", exact: true }).click();
  await ends.first().click();
  await sleep(600);
  await seen(page, `${name} asked before the end`, 30);
  await ends.last().click();
  await frame.getByText("All your answers are saved.").waitFor({ timeout: 20_000 });
}
async function takePlanets(page, right, name) {
  const frame = await toolFrame(page);
  const asked = [
    ["Which planet is known as the red planet?", "ChoiceB"],
    ["Which planet is the largest?", "ChoiceC"],
    ["Which planet is called the morning star?", "ChoiceA"],
  ];
  for (const [index, [prompt, correct]] of asked.entries()) {
    const shown = frame.locator("[data-choice-identifier]").first();
    await shown.waitFor({ timeout: 15_000 });
    if (index === 0) await seen(page, `${name} first question`, 40);
    await frame.locator(`[data-choice-identifier="${index < right ? correct : correct === "ChoiceA" ? "ChoiceB" : "ChoiceA"}"]`).click();
    if (index < asked.length - 1) {
      await next(frame);
      await frame.getByText(asked[index + 1][0].slice(0, 12)).first().waitFor({ timeout: 10_000 }).catch(() => {});
      await sleep(300);
    }
    void prompt;
  }
  await endTest(frame, page, name);
  await seen(page, `${name} ended`, 40);
}

const COURSE = `${MOODLE}/course/view.php?id=2`;
const activities = {};
/** Adds an activity of the tool as a teacher does, `pick` choosing in the picker. */
async function addActivity(page, name, pick) {
  await page.goto(COURSE);
  await openChooser(page);
  await page.locator(".modal.show").getByText("Provatia", { exact: true }).first().click();
  await page.locator(".modal.show").getByRole("button", { name: "Add", exact: true }).click();
  await page.waitForURL(/modedit/, { timeout: 15_000 });
  await page.locator("#id_name").waitFor();
  await seen(page, `${name} form before the choice`, 12);
  await page.getByRole("button", { name: "Select content" }).click();
  const picker = await toolFrame(page);
  await seen(page, `${name} picker`, 70);
  await pick(picker);
  await page.waitForFunction(() => document.querySelector("#id_name")?.value, undefined, { timeout: 15_000 });
  await sleep(500);
  await seen(page, `${name} form after the choice`, 12);
  const filled = await page.evaluate(() => Object.fromEntries(["id_name", "id_toolurl", "id_instructorcustomparameters", "id_grade_modgrade_point", "id_lineitemresourceid"].map((id) => [id, document.getElementById(id)?.value])));
  console.log(`  Moodle's form holds ${JSON.stringify(filled)}`);
  const called = await page.locator("#id_name").inputValue();
  await page.getByRole("button", { name: "Save and return to course" }).click();
  await page.waitForURL(/course\/view/);
  const id = sql(`SELECT cm.id FROM mdl_course_modules cm JOIN mdl_lti l ON l.id = cm.instance JOIN mdl_modules m ON m.id = cm.module AND m.name = 'lti' ORDER BY cm.id DESC LIMIT 1`);
  activities[name] = { id, called };
  console.log(`  the activity ${called} is ${id}`);
}
async function openChooser(page) {
  await page.locator('[data-role="end"]').first().click({ timeout: 2500 }).catch(() => {});
  const adds = page.locator('[data-action="open-chooser"]:visible, [data-action="open-addingcontent"]:visible').first();
  if ((await page.locator('[data-action="open-chooser"], [data-action="open-addingcontent"]').count()) === 0) await page.locator('input[name="setmode"]').click();
  await adds.waitFor({ timeout: 15_000 });
  await adds.click();
  const listed = page.locator('.dropdown-menu.show [data-action="open-chooser"]');
  await listed.or(page.locator(".modal.show")).first().waitFor({ timeout: 10_000 });
  if (await listed.isVisible()) await listed.click();
  await page.locator(".modal.show").waitFor();
  await sleep(1200);
  await page.locator(".modal.show").getByRole("tab", { name: "All", exact: true }).click({ timeout: 2500 }).catch(() => {});
}
const launch = async (page, name) => {
  await page.goto(`${MOODLE}/mod/lti/view.php?id=${activities[name].id}`);
  current = page;
};
const pickTest = (title, { limit, policy } = {}) => async (picker) => {
  const form = picker.locator('form:has([name="test"])');
  await form.getByRole("radio", { name: title }).check();
  if (policy) await form.locator("#review-policy").selectOption(policy);
  if (limit) await form.locator('[name="attempt_limit"]').fill(String(limit));
  await form.getByRole("button", { name: "Create the assessment and link it" }).click();
};

// ---------------------------------------------------------------------------

const admin = await step("the administrator signs in", () => person("admin"));
let registration;
await step("the tool is configured manually, by the table of the guide", async () => {
  const { page } = admin;
  await page.goto(`${MOODLE}/mod/lti/toolconfigure.php`);
  await seen(page, "manage tools", 40);
  await page.getByRole("link", { name: /configure a tool manually/i }).click();
  await page.locator("#id_lti_typename").waitFor();
  const expand = page.getByRole("button", { name: "Expand all" }).or(page.locator("a.collapseexpand"));
  await expand.first().click().catch(() => console.log("  nothing to expand"));
  await sleep(500);
  const before = await page.evaluate(() =>
    Object.fromEntries([...document.querySelectorAll('[name^="lti_"], [name^="ltiservice"]')].filter((field) => field.type !== "hidden").map((field) => [field.name, field.type === "checkbox" ? field.checked : field.selectedOptions ? field.selectedOptions[0]?.text : field.value])),
  );
  console.log(`  the form begins with ${JSON.stringify(before)}`);
  const fields = [
    ["fill", "Tool name", "Provatia"],
    ["fill", "Tool URL", `${TOOL}/launch`],
    ["select", "LTI version", "LTI 1.3"],
    ["select", "Public key type", "Keyset URL"],
    ["fill", "Public keyset URL", `${TOOL}/jwks`],
    ["fill", "Initiate login URL", `${TOOL}/login`],
    ["fill", "Redirection URI(s)", `${TOOL}/launch`],
    ["check", "Supports Deep Linking (Content-Item Message)"],
    ["fill", "Content Selection URL", `${TOOL}/launch`],
    ["select", "IMS LTI Assignment and Grade Services", "Use this service for grade sync only"],
    ["select", "Accept grades from the tool", "Always"],
  ];
  for (const [kind, label, value] of fields) {
    const field = page.getByLabel(label, { exact: true }).first();
    try {
      if (kind === "fill") await field.fill(value, { timeout: 4000 });
      if (kind === "select") await field.selectOption({ label: value }, { timeout: 4000 });
      if (kind === "check") await field.check({ timeout: 4000 });
      console.log(`  ${label}: ${value ?? "enabled"}`);
    } catch (error) {
      console.log(`  NOT AS THE GUIDE SAYS: ${label}: ${error.message.split("\n")[0]}`);
    }
  }
  await page.screenshot({ path: `${kept}/shots/tool-form.png`, fullPage: true });
  await page.locator("#id_submitbutton").click();
  await page.locator(".tool-card").first().waitFor({ timeout: 20_000 });
  await seen(page, "the tool is configured", 60);
  await page.locator(".tool-card .viewdetails").first().click();
  await page.locator(".modal.show").waitFor();
  await sleep(500);
  console.log((await page.locator(".modal.show").innerText()).replace(/^/gm, "  | "));
  await seen(page, "view configuration details", 5);
  registration = await page.locator(".tool-card").first().evaluate((card) => ({ ...card.dataset }));
  await page.keyboard.press("Escape");
});

await step("the operator registers the learning platform", async () => {
  const told = installation(
    ["run", "--rm", "--no-deps", "--no-TTY", "lti-tool", "platform", "register", "--issuer", registration.platformid, "--client-id", registration.clientid, "--deployment-id", registration.deploymentid, "--key-set-url", registration.publickeyseturl, "--authorization-url", registration.authrequesturl, "--token-url", registration.accesstokenurl],
    readFileSync(`${work}/credential.txt`),
  );
  console.log(told.replace(/^/gm, "  "));
  console.log(installation(["run", "--rm", "--no-deps", "--no-TTY", "lti-tool", "platform", "list"]).replace(/^/gm, "  "));
});

if (!registration) {
  console.log("without the tool there is nothing to go on with");
  process.exit(1);
}
const teacher = await step("the teacher signs in", () => person("tari"));
await step("the teacher looks for the tool, set up as the guide says", async () => {
  const { page } = teacher;
  await page.goto(COURSE);
  await openChooser(page);
  const names = await page.locator(".modal.show .optionname, .modal.show [data-region='chooser-option-container']").allInnerTexts();
  console.log(`  the chooser offers ${[...new Set(names.map((name) => name.trim().split("\n")[0]))].join(", ")}`);
  await seen(page, "activity chooser", 60);
  const there = await page.locator(".modal.show").getByText("Provatia", { exact: true }).count();
  console.log(`  Provatia stands in it ${there} times`);
  await page.keyboard.press("Escape");
  await page.goto(`${MOODLE}/mod/lti/coursetools.php?id=2`);
  await page.waitForLoadState("networkidle");
  await seen(page, "the external tools of the course", 60);
  if (there === 0) {
    await page.getByRole("checkbox", { name: "Show in activity chooser" }).or(page.getByRole("switch", { name: "Show in activity chooser" })).first().click();
    await sleep(1500);
    await seen(page, "shown in the chooser", 10);
  }
});

const addPlanets = () => addActivity(teacher.page, "planets", pickTest("Planets", { limit: 2, policy: "responses_and_solutions" }));
await step("the teacher adds Planets through the picker, Moodle as it was installed", addPlanets);
if (!activities.planets) {
  await step("Moodle may ask the addresses of the institution's own network, which the guide does not name", () => {
    const setting = (...value) => execFileSync("docker", ["exec", "--user", "www-data", "moodle", "php", "/var/www/html/admin/cli/cfg.php", "--name=curlsecurityblockedhosts", ...value], { encoding: "utf8" });
    console.log(`  it held ${JSON.stringify(setting())}`);
    setting("--set=");
  });
  await step("the teacher adds Planets through the picker", addPlanets);
}
await step("the teacher opens it", async () => {
  await launch(teacher.page, "planets");
  await toolFrame(teacher.page);
  await seen(teacher.page, "the teacher opens the activity");
});

const learner = await step("a learner signs in", () => person("budi"));
await step("a learner takes Planets, two of three right", async () => {
  await learner.page.goto(COURSE);
  await seen(learner.page, "the course as a learner", 40);
  await launch(learner.page, "planets");
  await takePlanets(learner.page, 2, "budi planets");
});
await step("the grade reaches Moodle", () => untilGrades(/Planets \| 3\.0+ \| budi \| 2\.0+ \| 2\.0+/));
await step("the grade as the learner and as the teacher", async () => {
  await learner.page.goto(`${MOODLE}/grade/report/user/index.php?id=2`);
  await seen(learner.page, "grades as the learner", 60);
  await teacher.page.goto(`${MOODLE}/grade/report/grader/index.php?id=2`);
  await seen(teacher.page, "grades as the teacher", 80);
});
await step("the learner opens it again: the choice, the answers, and a second attempt", async () => {
  const { page } = learner;
  await launch(page, "planets");
  await toolFrame(page);
  await seen(page, "budi standing");
  await (await toolFrame(page)).getByRole("button", { name: "See your answers" }).click();
  await sleep(2500);
  await seen(page, "budi answers");
  await launch(page, "planets");
  await (await toolFrame(page)).getByRole("button", { name: "Take it again" }).click();
  await sleep(1500);
  await takePlanets(page, 1, "budi planets again");
});
await step("the second, lower score replaces the first", () => untilGrades(/budi \| 1\.0+ \| 1\.0+/));
await step("a third time, beyond the limit", async () => {
  await launch(learner.page, "planets");
  await toolFrame(learner.page);
  await seen(learner.page, "budi beyond the limit");
});

await step("a test marked by a person: the picker first", async () => {
  const { page } = teacher;
  await page.goto(`${MOODLE}/course/modedit.php?add=lti&type&course=2&section=1&return=0&typeid=${registration.deploymentid}`);
  await page.getByRole("button", { name: "Select content" }).click();
  const picker = await toolFrame(page);
  await picker.locator("#title").fill("Mars");
  await picker.getByRole("button", { name: "Find" }).click();
  await sleep(1500);
  await seen(page, "picker with a test marked by a person", 60);
  await (await toolFrame(page)).getByRole("button", { name: "Cancel" }).click();
  await sleep(2500);
  await seen(page, "after Cancel in the picker", 25);
});
let marsDelivery;
await step("its delivery is made through the kernel's API and chosen", async () => {
  marsDelivery = await deliver("examination", "Mars, term examination");
  await addActivity(teacher.page, "mars", pickDelivery(/Mars, term examination/));
});
const second = await step("another learner signs in", () => person("citra"));
await step("a learner takes the test marked by a person", async () => {
  const { page } = second;
  await launch(page, "mars");
  const frame = await toolFrame(page);
  await choose(frame, "How many moons does Mars have?", "ChoiceB");
  await seen(page, "citra mars", 60);
  await next(frame);
  await choose(frame, "Which moon of Mars is larger?", "ChoiceA");
  await next(frame);
  await sleep(1000);
  await frame.locator("textarea, [contenteditable='true']").first().fill("Iron oxide covers its surface, which rusted when there was water.");
  await seen(page, "citra essay", 40);
  await next(frame);
  await sleep(800);
  const [chooser] = await Promise.all([page.waitForEvent("filechooser", { timeout: 15_000 }), frame.getByRole("button", { name: "Choose a file" }).click({ timeout: 15_000 })]);
  await chooser.setFiles({ name: "drawing.png", mimeType: "image/png", buffer: readFileSync(`${root}content/planets/images/mars.png`) });
  await sleep(2000);
  await seen(page, "citra drawing", 40);
  await endTest(frame, page, "citra mars");
  await seen(page, "citra mars ended");
});
await step("Moodle while the marks are awaited", async () => {
  await sleep(6000);
  console.log(grades().replace(/^/gm, "    "));
  await second.page.goto(`${MOODLE}/grade/report/user/index.php?id=2`);
  await seen(second.page, "grades while the marks are awaited", 50);
  await launch(second.page, "mars");
  await toolFrame(second.page);
  await seen(second.page, "citra mars again while the marks are awaited");
});
const marsAttempt = async () => (await kernel(`/v1/deliveries/${marsDelivery.id}/results`)).data[0].attempt;
const mark = async (scorer, scores) =>
  kernel(`/v1/attempts/${await marsAttempt()}/result/scores`, { body: { scorer, scores: scores.map(([key, value]) => ({ key, outcome: "SCORE", value: { base: { float: value } } })) } });
await step("the marker gives marks, 4 and 3", async () => {
  const result = await mark("rater-12", [["ESSAY", 4], ["DRAWING", 3]]);
  console.log(`  the result is ${result.status}, SCORE ${JSON.stringify(result.test_outcomes.SCORE)}`);
  await untilGrades(/Mars[^|]* \| 12\.0+ \| citra \| 9\.0+ \| 9\.0+/);
});
await step("a mark is corrected after it was sent", async () => {
  await mark("rater-31", [["ESSAY", 2]]);
  await untilGrades(/citra \| 7\.0+ \| 7\.0+/);
});
await step("a key is corrected after the scores were sent, and every attempt scored again", async () => {
  const response = await fetch(`${KERNEL}/v1/packages`, { method: "POST", headers: { authorization: `Bearer ${secret("marker")}`, "content-type": "application/zip" }, body: readFileSync(`${work}/planets-corrected.zip`) });
  const { items } = await response.json();
  const item = items.find(({ qti_identifier }) => qti_identifier === "largest-planet");
  const [test] = JSON.parse(readFileSync(`${work}/planets.json`, "utf8")).tests;
  const { data } = await kernel(`/v1/deliveries?test=${test.id}`);
  console.log(`  the deliveries of Planets: ${data.map(({ id, title, state }) => `${id} ${title} ${state}`).join(", ")}`);
  const told = await kernel(`/v1/deliveries/${data[0].id}/rescoring`, { body: { item: item.id, version: item.version } });
  console.log(`  ${JSON.stringify(told.replacements)} ${JSON.stringify(told.rescoring)}`);
  await untilGrades(/Planets \| 3\.0+ \| budi \| 2\.0+ \| 2\.0+/);
  const annulled = await kernel(`/v1/deliveries/${data[0].id}/rescoring`, { body: { item: item.id, annulled: true } });
  console.log(`  annulled: ${JSON.stringify(annulled.rescoring)}`);
  await sleep(8000);
  console.log(grades().replace(/^/gm, "    "));
});

await step("the teacher adds the test of every interaction, a spoken answer among them", async () => {
  await deliver("places", "Every interaction and sound, in class");
  await addActivity(teacher.page, "every", pickDelivery(/Every interaction and sound, in class/));
});
await step("a learner speaks an answer inside Moodle's frame", async () => {
  const { page } = learner;
  await launch(page, "every");
  const frame = await toolFrame(page);
  await sleep(2500);
  await seen(page, "a formula in Moodle's frame", 40);
  await next(frame);
  await sleep(2500);
  await seen(page, "a sound that starts by itself in Moodle's frame", 50);
  await next(frame);
  await sleep(2500);
  await seen(page, "a spoken answer in Moodle's frame", 50);
  await sleep(16_000);
  await seen(page, "a spoken answer after its time", 50);
});

await step("the same attempt in two tabs", async () => {
  const { page, context } = learner;
  await launch(page, "every");
  const first = await toolFrame(page);
  const other = await context.newPage();
  await other.goto(`${MOODLE}/mod/lti/view.php?id=${activities.every.id}`);
  const frame = await toolFrame(other);
  await sleep(2500);
  await seen(page, "the first tab once a second is open", 40);
  await seen(other, "the second tab", 40);
  await next(frame).catch((error) => console.log(`  the second tab does not go on: ${error.message.split("\n")[0]}`));
  await next(first).catch((error) => console.log(`  the first tab does not go on: ${error.message.split("\n")[0]}`));
  await sleep(2500);
  await seen(page, "the first tab after both went on", 40);
  await seen(other, "the second tab after both went on", 40);
  await other.close();
});

await step("Moodle's session ends while the player is open", async () => {
  const { page, context } = learner;
  await launch(page, "every");
  const frame = await toolFrame(page);
  await sleep(1500);
  await context.clearCookies({ domain: "moodle.campus.test" });
  await next(frame);
  await sleep(1500);
  await seen(page, "the player after Moodle's session ended", 30);
  await page.reload();
  await sleep(2000);
  await seen(page, "loaded again after Moodle's session ended", 30);
  delete people["budi-chrome"];
});

const expire = () =>
  execFileSync("installation/installation.sh", ["compose", "exec", "--no-TTY", "postgres", "psql", "--username=postgres", "--dbname=provatia", "--command", "UPDATE candidate_session_tokens SET expires_at = now() - interval '1 second'"], { cwd: root, encoding: "utf8" });
await step("the learner's session of the player ends while it is open", async () => {
  const { page } = second;
  await launch(page, "every");
  const frame = await toolFrame(page);
  await sleep(2500);
  console.log(`  ${expire().trim()}`);
  await next(frame);
  await sleep(4000);
  await seen(page, "the player once its session has ended", 40);
  await launch(page, "every");
  await toolFrame(page);
  await sleep(2500);
  await seen(page, "opened again from Moodle after the session ended", 40);
});

await step("the tool opened in a new window", async () => {
  const { page } = admin;
  await page.goto(`${MOODLE}/mod/lti/toolconfigure.php`);
  await page.locator(".tool-card .edit").first().click();
  await page.locator("#id_lti_launchcontainer").selectOption({ label: "New window" });
  await page.locator("#id_submitbutton").click();
  await page.locator(".tool-card").first().waitFor({ timeout: 20_000 });
  const { page: at, context } = second;
  const opened = context.waitForEvent("page", { timeout: 8000 }).catch(() => undefined);
  await launch(at, "planets");
  const popup = (await opened) ?? (await (async () => {
    const pressed = context.waitForEvent("page", { timeout: 8000 });
    await at.getByRole("link", { name: /open/i }).first().click();
    return pressed;
  })());
  await popup.waitForLoadState("load");
  await sleep(2500);
  await seen(at, "Moodle's page beside the new window", 25);
  await seen(popup, "the tool in a new window", 40);
  await takePlanets(popup, 3, "citra planets in a new window");
  await popup.close();
  await untilGrades(/Planets \| 3\.0+ \| citra \| 3\.0+/);
});
await step("the tool in the existing window", async () => {
  const { page } = admin;
  await page.goto(`${MOODLE}/mod/lti/toolconfigure.php`);
  await page.locator(".tool-card .edit").first().click();
  await page.locator("#id_lti_launchcontainer").selectOption({ label: "Existing window" });
  await page.locator("#id_submitbutton").click();
  await page.locator(".tool-card").first().waitFor({ timeout: 20_000 });
  const { page: at } = second;
  await launch(at, "planets");
  await toolFrame(at);
  await seen(at, "the tool in the existing window", 40);
  await (await toolFrame(at)).getByRole("button", { name: "Take it again" }).click();
  await sleep(1500);
  await takePlanets(at, 3, "citra planets in the existing window");
  await page.goto(`${MOODLE}/mod/lti/toolconfigure.php`);
  await page.locator(".tool-card .edit").first().click();
  await page.locator("#id_lti_launchcontainer").selectOption({ label: "Embed, without blocks" });
  await page.locator("#id_submitbutton").click();
  await page.locator(".tool-card").first().waitFor({ timeout: 20_000 });
});

await step("the teacher duplicates the activity, and a learner takes the copy", async () => {
  const { page } = teacher;
  await page.goto(COURSE);
  const card = page.locator(`#module-${activities.planets.id}`);
  await card.locator('[data-bs-toggle="dropdown"], .dropdown-toggle').first().click();
  await card.getByRole("menuitem", { name: "Duplicate" }).or(card.getByText("Duplicate", { exact: true })).first().click();
  await sleep(4000);
  await seen(page, "the activity duplicated", 60);
  const id = sql("SELECT max(cm.id) FROM mdl_course_modules cm JOIN mdl_modules m ON m.id = cm.module AND m.name = 'lti'");
  activities.copy = { id };
  await launch(second.page, "copy");
  await toolFrame(second.page);
  await seen(second.page, "citra opens the copy");
  await sleep(5000);
  console.log(grades().replace(/^/gm, "    "));
});

for (const browser of ["firefox", "webkit"]) {
  await step(`a learner in ${browser}`, async () => {
    const { page } = await person("budi", browser);
    await launch(page, "every");
    await toolFrame(page);
    await sleep(3000);
    await seen(page, `budi in ${browser}`, 50);
  });
}

await step("a learner whose Moodle speaks Indonesian", async () => {
  try {
    execFileSync("docker", ["exec", "--user", "www-data", "moodle", "php", "-r", 'define("CLI_SCRIPT", true); require "/var/www/html/config.php"; $controller = new \\tool_langimport\\controller(); $controller->install_languagepacks("id"); echo implode("\\n", array_merge($controller->info, $controller->errors)), "\\n";'], { encoding: "utf8", stdio: ["ignore", "inherit", "inherit"] });
  } catch (error) {
    console.log(`  the language was not installed: ${error.message.split("\n")[0]}`);
  }
  sql("UPDATE mdl_user SET lang = 'id' WHERE username = 'citra'");
  const { page, context } = second;
  await context.clearCookies({ domain: "moodle.campus.test" });
  delete people["citra-chrome"];
  await signIn(page, "citra");
  await launch(page, "planets");
  await toolFrame(page);
  await seen(page, "citra reads Indonesian", 40);
});

say("the end");
console.log(grades().replace(/^/gm, "    "));
console.log(failures.length === 0 ? "every step went through" : `${failures.length} steps failed: ${failures.join("; ")}`);
for (const { context } of Object.values(people)) await context.close().catch(() => {});
await learner?.context.close().catch(() => {});
await second?.context.close().catch(() => {});
process.exit(0);
