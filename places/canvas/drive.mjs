// Goes through Canvas's pages as its administrator, a teacher, and learners
// do, with the LTI tool of the installation of run.sh. What the guide says is
// tried in the pages first; where that fails, Canvas's API does it, so that
// the steps after it are still seen.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import {
  TOOL, annulLargest, browserOf, correctKey, deliver, failures, installation, kernel, pickDelivery, pickTest, planetsTaken, say, seen, step, takeMars, takePlanets, toolFrame, work,
} from "../learning-platform.mjs";

const CANVAS = "https://canvas.campus.test";
const PASSWORD = "Kampus-2026!";
const people = {};

/** A person at a browser of their own, signed in to Canvas. */
async function person(login, browser = "chrome", options = {}) {
  const key = `${login.split("@")[0]}-${browser}`;
  if (people[key]) return people[key];
  const at = await browserOf(key, browser, options);
  const { page } = at;
  await page.goto(`${CANVAS}/login/canvas`);
  await page.locator("#pseudonym_session_unique_id").fill(login);
  await page.locator("#pseudonym_session_password").fill(PASSWORD);
  await page.locator('#login_form [type="submit"]').click();
  await page.waitForURL((url) => !url.pathname.startsWith("/login"), { timeout: 60_000 });
  await page.waitForLoadState("load");
  if (await page.locator('input[name="user[terms_of_use]"][type="checkbox"]').count()) {
    await page.locator('input[name="user[terms_of_use]"][type="checkbox"]').check();
    await page.locator('[type="submit"]').first().click();
    await page.waitForLoadState("load");
  }
  console.log(`  ${key} is signed in, at ${page.url()}`);
  people[key] = { ...at, name: login };
  return people[key];
}
/** Canvas's API, by the session of the person whose page this is. */
async function api(page, method, path, body) {
  const answer = await page.evaluate(
    async ([method, path, body]) => {
      const token = decodeURIComponent((document.cookie.match(/_csrf_token=([^;]+)/) ?? [])[1] ?? "");
      const response = await fetch(path, { method, headers: { "content-type": "application/json", accept: "application/json", "x-csrf-token": token }, body: body && JSON.stringify(body) });
      return { status: response.status, text: (await response.text()).replace(/^while\(1\);/, "") };
    },
    [method, path, body],
  );
  if (answer.status >= 300) throw new Error(`${method} ${path} was refused with ${answer.status}: ${answer.text.slice(0, 500)}`);
  return answer.text ? JSON.parse(answer.text) : undefined;
}
const sql = (query) =>
  execFileSync("docker", ["exec", "canvas-postgres", "psql", "--username=postgres", "--dbname=canvas_production", "--tuples-only", "--no-align", "--field-separator= | ", "--command", query], { encoding: "utf8" }).trim();
/** The submissions of the course, as Canvas's database holds them. */
const submissions = () =>
  sql(
    "SELECT a.title, a.points_possible, a.allowed_attempts, u.name, s.score, s.published_score, s.attempt, s.workflow_state, s.submission_type, to_char(s.submitted_at, 'HH24:MI:SS'), to_char(s.cached_due_date, 'HH24:MI:SS'), s.points_deducted FROM submissions s JOIN assignments a ON a.id = s.assignment_id JOIN users u ON u.id = s.user_id WHERE s.workflow_state <> 'deleted' ORDER BY a.id, u.name",
  );
const tell = () => console.log(`    title | of | attempts allowed | who | score | published | attempt | state | type | submitted at | due at | deducted\n${submissions().replace(/^/gm, "    ")}`);
async function untilSubmissions(expected, seconds = 90) {
  const from = Date.now();
  while (Date.now() < from + seconds * 1000 && !expected.test(submissions())) await sleep(1000);
  console.log(`  after ${Math.round((Date.now() - from) / 1000)} s:`);
  tell();
  if (!expected.test(submissions())) throw new Error(`the submissions do not hold ${expected}`);
}
/** What the tool logged since the last call, but what went well. */
let told = 0;
function toolLog() {
  const lines = installation(["logs", "--no-log-prefix", "lti-tool"]).split("\n");
  for (const line of lines.slice(told)) if (line && !line.includes('"level":"info"')) console.log(`  the tool logs ${line.slice(0, 600)}`);
  told = lines.length;
}

// ---------------------------------------------------------------------------

const admin = await step("the administrator signs in", () => person("admin@campus.test"));
const account = sql("SELECT id FROM accounts WHERE name = 'Campus'").split("\n")[0];
let course;
await step("a course, a teacher, and learners, by Canvas's API", async () => {
  const { page } = admin;
  console.log(`  the accounts are ${sql("SELECT id, name, root_account_id FROM accounts ORDER BY id").replace(/\n/g, "; ")}`);
  await seen(page, "the administrator's first page", 30);
  course = (await api(page, "POST", `/api/v1/accounts/${account}/courses`, { course: { name: "Sains kelas 11", course_code: "SAINS" }, offer: true })).id;
  for (const [name, login, type] of [["Tari Lestari", "tari@campus.test", "TeacherEnrollment"], ["Budi Santoso", "budi@campus.test", "StudentEnrollment"], ["Citra Dewi", "citra@campus.test", "StudentEnrollment"]]) {
    const user = await api(page, "POST", `/api/v1/accounts/${account}/users`, { user: { name, terms_of_use: true, skip_registration: true }, pseudonym: { unique_id: login, password: PASSWORD, send_confirmation: false }, communication_channel: { type: "email", address: login, skip_confirmation: true } });
    await api(page, "POST", `/api/v1/courses/${course}/enrollments`, { enrollment: { user_id: user.id, type, enrollment_state: "active", notify: false } });
    if (login.startsWith("citra")) people.citraId = user.id;
  }
  await api(page, "PUT", `/api/v1/courses/${course}`, { course: { event: "offer" } });
  console.log(`  the course is ${course}, the account ${account}`);
});

let clientId;
await step("the LTI key by manual entry, by the table of the guide", async () => {
  const { page } = admin;
  await page.goto(`${CANVAS}/accounts/${account}/developer_keys`);
  await page.locator("#add-developer-key-button").click({ timeout: 60_000 });
  await page.getByRole("menuitem", { name: /LTI Key/ }).click();
  await page.locator('[name="target_link_uri"]').waitFor();
  await sleep(1000);
  await seen(page, "the form of an LTI key", 120);
  await page.getByLabel("Key Name:").fill("Provatia");
  const fields = [
    ["Title", '[name="title"]', "Provatia"],
    ["Description", '[name="description"]', "Examinations with Provatia"],
    ["Redirect URIs:", '[name="developer_key[redirect_uris]"]', `${TOOL}/launch`],
    ["Target Link URI", '[name="target_link_uri"]', `${TOOL}/launch`],
    ["OpenID Connect Initiation Url", '[name="oidc_initiation_url"]', `${TOOL}/login`],
  ];
  for (const [label, selector, value] of fields) {
    await page.locator(selector).fill(value);
    console.log(`  ${label}: ${value}`);
  }
  await page.getByRole("combobox", { name: /JWK Method/ }).click();
  await page.getByRole("option", { name: "Public JWK URL" }).click();
  await page.locator('[name="public_jwk_url"]').fill(`${TOOL}/jwks`);
  await page.getByRole("button", { name: "LTI Advantage Services" }).click();
  await sleep(500);
  console.log("  the services are named, and none by its scope:");
  for (const label of await page.locator('label:has([name="services"]), [name="services"] ~ label').allInnerTexts()) console.log(`    ${label.trim()}`);
  console.log(`  the page shows the address of a scope: ${(await page.locator("body").innerText()).includes("lti-ags/scope/score")}`);
  await seen(page, "the services of the key", 160);
  await page.locator('[name="services"][value="https://purl.imsglobal.org/spec/lti-ags/scope/score"]').check({ force: true });
  await page.getByRole("combobox", { name: /Placements/ }).click();
  await page.getByRole("option", { name: "Assignment Selection" }).click();
  await page.getByRole("heading", { name: "Configure", exact: true }).click();
  await sleep(500);
  const placement = page.getByRole("button", { name: "Assignment Selection", exact: true });
  await placement.last().click({ timeout: 5000 }).catch((error) => console.log(`  ${error.message.split("\n")[0]}`));
  await sleep(500);
  await seen(page, "the placement of the key", 200);
  await page.locator('[name="assignment_selection_message_type"][value="LtiDeepLinkingRequest"]').check({ force: true });
  await page.getByRole("button", { name: /^Save/ }).last().click();
  await page.getByRole("dialog").waitFor({ state: "detached", timeout: 20_000 });
  await sleep(1500);
  await seen(page, "the key is made", 80);
  await page.locator("label").filter({ hasText: /^On/ }).last().click();
  await page.getByRole("button", { name: /Switch to On|Confirm|OK/ }).click({ timeout: 8000 }).catch(() => console.log("  it was not asked to confirm"));
  await sleep(2000);
  await seen(page, "the key is on", 60);
  clientId = sql("SELECT id FROM developer_keys WHERE is_lti_key IS TRUE OR name = 'Provatia' ORDER BY id DESC LIMIT 1");
  console.log(`  the state of the key: ${sql("SELECT developer_key_id, account_id, workflow_state FROM developer_key_account_bindings ORDER BY id DESC LIMIT 1")}`);
});
const global = (id) => String(10_000_000_000_000n + BigInt(id));
if (!clientId || !/on$/.test(sql("SELECT workflow_state FROM developer_key_account_bindings ORDER BY id DESC LIMIT 1"))) {
  await step("the LTI key by Canvas's API instead", async () => {
    const { page } = admin;
    if (!clientId) {
      const made = await api(page, "POST", `/api/lti/accounts/${account}/developer_keys/tool_configuration`, {
        tool_configuration: {
          settings: {
            title: "Provatia", description: "Examinations with Provatia", target_link_uri: `${TOOL}/launch`, oidc_initiation_url: `${TOOL}/login`, public_jwk_url: `${TOOL}/jwks`,
            scopes: ["https://purl.imsglobal.org/spec/lti-ags/scope/score"],
            extensions: [{ platform: "canvas.instructure.com", settings: { placements: [{ placement: "assignment_selection", message_type: "LtiDeepLinkingRequest" }] } }],
          },
        },
        developer_key: { name: "Provatia", redirect_uris: `${TOOL}/launch`, scopes: ["https://purl.imsglobal.org/spec/lti-ags/scope/score"] },
      });
      clientId = String(BigInt(made.developer_key.id) % 10_000_000_000_000n);
    }
    await api(page, "POST", `/api/v1/accounts/${account}/developer_keys/${global(clientId)}/developer_key_account_bindings`, { developer_key_account_binding: { workflow_state: "on" } });
    console.log(`  the key is ${global(clientId)}`);
  });
}

let deployment;
await step("the app is installed by its client ID, and shows its deployment ID", async () => {
  const { page } = admin;
  await page.goto(`${CANVAS}/accounts/${account}/settings`);
  await page.waitForLoadState("networkidle").catch(() => {});
  await page.getByRole("tab", { name: "Apps", exact: true }).click({ timeout: 15_000 });
  await sleep(1500);
  await page.getByText("View App Configurations").click({ timeout: 4000 }).catch(() => {});
  await seen(page, "the apps of the account", 60);
  await page.locator("#add-app-button").click();
  await page.locator("#configuration_type_selector").selectOption("byClientId");
  await page.locator('[name="client_id"]').fill(global(clientId));
  await page.getByRole("dialog").getByRole("button", { name: "Submit" }).click();
  await sleep(2500);
  await seen(page, "the app asks before it is installed", 60);
  await page.getByRole("button", { name: "Install" }).click();
  const settings = page.getByRole("button", { name: "Provatia Settings" });
  await settings.waitFor({ timeout: 20_000 });
  await settings.click();
  await sleep(500);
  await seen(page, "the app's menu", 60);
  await page.getByText("Deployment Id", { exact: true }).first().click();
  await sleep(800);
  await seen(page, "the deployment ID", 60);
  deployment = (await page.locator("body").innerText()).match(/\b\d+:[0-9a-f]{40}\b/)?.[0];
  console.log(`  the deployment ID read from the page is ${deployment}`);
  await page.getByRole("button", { name: "Close" }).last().click().catch(() => {});
});
if (!deployment) {
  await step("the app installed by Canvas's API instead", async () => {
    const { page } = admin;
    await page.goto(`${CANVAS}/accounts/${account}`);
    if (sql("SELECT count(*) FROM context_external_tools WHERE workflow_state <> 'deleted'") === "0") await api(page, "POST", `/api/v1/accounts/${account}/external_tools`, { client_id: global(clientId) });
    const [tool] = await api(page, "GET", `/api/v1/accounts/${account}/external_tools`);
    deployment = tool.deployment_id;
    console.log(`  ${JSON.stringify({ id: tool.id, name: tool.name, deployment_id: tool.deployment_id, privacy_level: tool.privacy_level })}`);
  });
}

await step("the app in Canvas Apps, which Canvas calls the primary home of such tools", async () => {
  const { page } = admin;
  await page.goto(`${CANVAS}/accounts/${account}/apps/manage`);
  await page.getByRole("link", { name: "Provatia" }).first().waitFor({ timeout: 20_000 });
  await seen(page, "Canvas Apps, manage", 120);
  await page.getByRole("link", { name: "Provatia" }).first().click();
  await sleep(3000);
  await seen(page, "Provatia in Canvas Apps", 120);
  console.log(`  the page names the deployment ID: ${(await page.locator("body").innerText()).match(/Deployment ID: \S+/)?.[0]}`);
});

await step("the operator registers the learning platform", () => {
  const answer = installation(
    ["run", "--rm", "--no-deps", "--no-TTY", "lti-tool", "platform", "register", "--issuer", "https://canvas.instructure.com", "--client-id", global(clientId), "--deployment-id", deployment, "--key-set-url", `${CANVAS}/api/lti/security/jwks`, "--authorization-url", `${CANVAS}/api/lti/authorize_redirect`, "--token-url", `${CANVAS}/login/oauth2/token`],
    readFileSync(`${work}/credential.txt`),
  );
  console.log(answer.replace(/^/gm, "  "));
});

const teacher = await step("the teacher signs in", () => person("tari@campus.test"));
const assignments = {};
/** Makes an assignment of the tool as a teacher does, `pick` choosing in the picker. */
async function addAssignment(page, name, pick) {
  await page.goto(`${CANVAS}/courses/${course}/assignments/new`);
  await page.locator("#assignment_submission_type").selectOption("external_tool", { timeout: 60_000 });
  await page.locator("#assignment_external_tool_tag_attributes_url_find").click();
  const offered = page.locator("#context_external_tools_select .tools .tool").filter({ hasText: "Provatia" }).first();
  await offered.waitFor({ timeout: 20_000 });
  await seen(page, `${name} the tools a teacher is offered`, 12);
  await offered.locator("a").first().click();
  const picker = await toolFrame(page, 40);
  await sleep(800);
  await seen(page, `${name} picker`, 70);
  await pick(picker);
  await page.waitForFunction(() => document.querySelector("#external_tool_create_url")?.value || document.querySelector("#assignment_name")?.value, undefined, { timeout: 20_000 });
  await sleep(800);
  await seen(page, `${name} after the choice`, 12);
  const select = page.locator(".ui-dialog:visible").getByRole("button", { name: "Select", exact: true });
  if (await select.isVisible().catch(() => false)) await select.click();
  await sleep(500);
  const filled = await page.evaluate(() => Object.fromEntries(["assignment_name", "assignment_points_possible", "assignment_external_tool_tag_attributes_url", "assignment_external_tool_tag_attributes_custom_params", "assignment_external_tool_tag_attributes_line_item"].map((id) => [id, document.getElementById(id)?.value])));
  console.log(`  Canvas's form holds ${JSON.stringify(filled)}`);
  await seen(page, `${name} form after the choice`, 12);
  await page.locator(".save_and_publish").first().click();
  await page.waitForURL(/assignments\/\d+(\?|$)/, { timeout: 30_000 });
  await page.waitForLoadState("load");
  assignments[name] = page.url().match(/assignments\/(\d+)/)[1];
  console.log(`  the assignment ${filled.assignment_name} is ${assignments[name]}`);
  await toolFrame(page, 20).catch((error) => console.log(`  ${error.message}`));
  await seen(page, `${name} as the teacher sees it`, 40);
}
const launch = (page, name) => page.goto(`${CANVAS}/courses/${course}/assignments/${assignments[name]}`);

await step("the teacher makes an assignment of Planets through the picker", () => addAssignment(teacher.page, "planets", pickTest("Planets", { limit: 2, policy: "responses_and_solutions" })));
const learner = await step("a learner signs in", () => person("budi@campus.test"));
await step("a learner takes Planets, two of three right", async () => {
  await launch(learner.page, "planets");
  await takePlanets(learner.page, 2, "budi planets");
});
await step("the score reaches Canvas", () => untilSubmissions(/Planets \| 3[.0]* \|[^|]*\| Budi Santoso \| 2[.0]* /));
toolLog();
await step("the grade as the learner and as the teacher", async () => {
  await learner.page.goto(`${CANVAS}/courses/${course}/grades`);
  await learner.page.waitForLoadState("networkidle").catch(() => {});
  await seen(learner.page, "grades as the learner", 70);
  await teacher.page.goto(`${CANVAS}/courses/${course}/gradebook`);
  await teacher.page.waitForLoadState("networkidle").catch(() => {});
  await sleep(3000);
  await seen(teacher.page, "the gradebook as the teacher", 60);
});
await step("the learner opens it again, and takes it a second time with a lower score", async () => {
  const { page } = learner;
  await launch(page, "planets");
  await toolFrame(page);
  await seen(page, "budi standing");
  await (await toolFrame(page)).getByRole("button", { name: "Take it again" }).click();
  await sleep(1500);
  await takePlanets(page, 1, "budi planets again");
  await untilSubmissions(/Budi Santoso \| 1[.0]* /);
});
toolLog();

const second = await step("another learner signs in", () => person("citra@campus.test"));
await step("an assignment of one attempt, whose key is corrected after the score arrived", async () => {
  await addAssignment(teacher.page, "once", pickTest("Planets", { limit: 1 }));
  await teacher.page.goto(`${CANVAS}/courses/${course}`);
  await api(teacher.page, "PUT", `/api/v1/courses/${course}/assignments/${assignments.once}`, { assignment: { allowed_attempts: 1, name: "Planets, one attempt" } });
  await launch(second.page, "once");
  await takePlanets(second.page, 2, "citra planets once");
  await untilSubmissions(/one attempt \| 3[.0]* \| 1 \| Citra Dewi \| 2[.0]* /);
  toolLog();
  await correctKey(await planetsTaken());
  // The largest planet was answered with the key of before, so that each loses it.
  await untilSubmissions(/one attempt \| 3[.0]* \| 1 \| Citra Dewi \| 1[.0]* /, 40).finally(toolLog);
});

await step("the question is annulled after that", async () => {
  await annulLargest(await planetsTaken());
  await sleep(10_000);
  tell();
  toolLog();
});
await step("the two placements that Canvas's form begins with, and the guide does not name", async () => {
  await admin.page.goto(`${CANVAS}/accounts/${account}`);
  const link = admin.page.getByRole("navigation").getByRole("link", { name: "Provatia" });
  console.log(`  the account's navigation holds Provatia ${await link.count()} times`);
  if (await link.count()) {
    await link.first().click();
    await toolFrame(admin.page).catch((error) => console.log(`  ${error.message}`));
    await seen(admin.page, "Provatia in the account's navigation", 30);
  }
  const { page } = teacher;
  await page.goto(`${CANVAS}/courses/${course}`);
  const [tool] = await api(page, "GET", `/api/v1/courses/${course}/external_tools?include_parents=true`);
  console.log(`  a course has it for ${Object.keys(tool).filter((key) => tool[key]?.message_type).map((key) => `${key} (${tool[key].message_type})`).join(", ")}`);
  const module = await api(page, "POST", `/api/v1/courses/${course}/modules`, { module: { name: "Week 1" } });
  await api(page, "PUT", `/api/v1/courses/${course}/modules/${module.id}`, { module: { published: true } });
  const item = await api(page, "POST", `/api/v1/courses/${course}/modules/${module.id}/items`, { module_item: { title: "Provatia, from the module", type: "ExternalTool", external_url: `${TOOL}/launch`, content_id: tool.id } });
  await api(page, "PUT", `/api/v1/courses/${course}/modules/${module.id}/items/${item.id}`, { module_item: { published: true } });
  for (const [who, at] of [["teacher", page], ["learner", learner.page]]) {
    await at.goto(`${CANVAS}/courses/${course}/modules/items/${item.id}`);
    await toolFrame(at).catch((error) => console.log(`  ${error.message}`));
    await seen(at, `a link of the module that no picker made, as the ${who}`, 30);
  }
  toolLog();
});

let marsDelivery;
await step("a test marked by a person after the due date, where lateness costs points", async () => {
  marsDelivery = await deliver("examination", "Mars, term examination");
  await addAssignment(teacher.page, "mars", pickDelivery(/Mars, term examination/));
  await teacher.page.goto(`${CANVAS}/courses/${course}`);
  await api(teacher.page, "POST", `/api/v1/courses/${course}/late_policy`, { late_policy: { late_submission_deduction_enabled: true, late_submission_deduction: 10, late_submission_interval: "day" } });
  const due = new Date(Date.now() + 120_000).toISOString();
  await api(teacher.page, "PUT", `/api/v1/courses/${course}/assignments/${assignments.mars}`, { assignment: { due_at: due } });
  console.log(`  it is due at ${due}`);
  await launch(second.page, "mars");
  await takeMars(second.page, "citra mars");
  await sleep(8000);
  tell();
  toolLog();
  await launch(second.page, "mars");
  await toolFrame(second.page);
  await seen(second.page, "citra mars while the marks are awaited", 40);
  await sleep(Math.max(0, Date.parse(due) + 65_000 - Date.now()));
  const [{ attempt }] = (await kernel(`/v1/deliveries/${marsDelivery.id}/results`)).data;
  const mark = (scorer, scores) => kernel(`/v1/attempts/${attempt}/result/scores`, { body: { scorer, scores: scores.map(([key, value]) => ({ key, outcome: "SCORE", value: { base: { float: value } } })) } });
  const result = await mark("rater-12", [["ESSAY", 4], ["DRAWING", 3]]);
  console.log(`  marked at ${new Date().toISOString()}: ${result.status}, SCORE ${JSON.stringify(result.test_outcomes.SCORE)}`);
  await sleep(15_000);
  tell();
  toolLog();
  await second.page.goto(`${CANVAS}/courses/${course}/grades`);
  await second.page.waitForLoadState("networkidle").catch(() => {});
  await seen(second.page, "grades of the learner whose essay was marked later", 90);
  await second.page.goto(`${CANVAS}/courses/${course}/assignments/${assignments.mars}/submissions/${people.citraId}`);
  await second.page.waitForLoadState("networkidle").catch(() => {});
  await seen(second.page, "the submission of the learner whose essay was marked later", 60);
  if (!/Mars[^\n]*Citra Dewi \| 9[.0]* /.test(submissions())) throw new Error("the learner does not have the 9 points the marks give");
});

await step("a spoken answer inside Canvas's frame", async () => {
  await deliver("places", "Every interaction and sound, in class");
  await addAssignment(teacher.page, "every", pickDelivery(/Every interaction and sound, in class/));
  const { page } = learner;
  await launch(page, "every");
  const frame = await toolFrame(page);
  console.log(`  the frame allows ${await page.locator("iframe.tool_launch, iframe#tool_content").first().getAttribute("allow")}`);
  await frame.locator('[part="next"]').click();
  await sleep(2500);
  await seen(page, "a sound that starts by itself in Canvas's frame", 40);
  await frame.locator('[part="next"]').click();
  await sleep(18_000);
  await seen(page, "a spoken answer in Canvas's frame", 50);
});
await step("a learner whose Canvas speaks Indonesian", async () => {
  const { page } = second;
  await page.goto(`${CANVAS}/courses/${course}`);
  await api(page, "PUT", "/api/v1/users/self", { user: { locale: "id" } });
  await launch(page, "planets");
  await toolFrame(page);
  await sleep(1500);
  await seen(page, "citra reads Indonesian", 40);
});
for (const browser of ["firefox", "webkit"]) {
  await step(`a learner in ${browser}`, async () => {
    const { page } = await person("budi@campus.test", browser);
    await launch(page, "every");
    await toolFrame(page);
    await sleep(3000);
    await seen(page, `budi in ${browser}`, 40);
  });
}
await step("the assignment is copied, and a learner takes the copy", async () => {
  const { page } = teacher;
  await page.goto(`${CANVAS}/courses/${course}`);
  const copy = await api(page, "POST", `/api/v1/courses/${course}/assignments/${assignments.planets}/duplicate`);
  await api(page, "PUT", `/api/v1/courses/${course}/assignments/${copy.id}`, { assignment: { published: true } });
  assignments.copy = copy.id;
  await launch(second.page, "copy");
  await toolFrame(second.page);
  await seen(second.page, "citra opens the copy", 40);
});

say("the end");
tell();
toolLog();
console.log(failures.length === 0 ? "every step went through" : `${failures.length} steps failed: ${failures.join("; ")}`);
for (const { context } of Object.values(people)) await context?.close().catch(() => {});
process.exit(0);
