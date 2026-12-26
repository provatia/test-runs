// The staff's requests to an assessment platform that a run serves, each one
// command, which keep what later ones need in the file named by STATE.
//   enrol <public url> <invitation link> <email address>
//   import <package.zip>
//   draft <name> <test> <candidates> [<settings>]   an examination, not yet published
//   settings <name> <directory> <settings>          what Safe Exam Browser is told beside
//   keys <name> <Browser Exam Key>...               the keys it lists
//   publish <name>
//   configuration <name> <file.seb>
//   get|post|patch|delete <path> [<body>]           {name} in the path is that examination
//   admit <name>
//   suspend|resume|admit-one <name> <candidate, from 1>
//   code <name> <candidate, from 1>
//   field <name> <member>
//   authenticator                                   the next code of the authenticator app
//   enter|begin <name> <candidate, from 1>          as that candidate does, at a computer of their own
import { createHmac } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

const FILE = process.env.STATE;
const PASSWORD = "lima belas huruf saja";
const COOKIE = "__Host-provatia-staff-session";
const state = existsSync(FILE) ? JSON.parse(readFileSync(FILE, "utf8")) : { examinations: {} };
const keep = () => writeFileSync(FILE, JSON.stringify(state, undefined, 1));

function codeAt(key, step) {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const bits = [...key.replace(/\s/g, "")].map((letter) => alphabet.indexOf(letter).toString(2).padStart(5, "0")).join("");
  const bytes = Buffer.from((bits.match(/.{8}/g) ?? []).map((byte) => parseInt(byte, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(step));
  const digest = createHmac("sha1", bytes).update(counter).digest();
  return String((digest.readUInt32BE(digest.at(-1) & 15) & 0x7fffffff) % 1e6).padStart(6, "0");
}
const stepNow = () => Math.floor(Date.now() / 30_000);

async function answered(response, what) {
  if (!response.ok) throw new Error(`${what} was refused with ${response.status}: ${await response.text()}`);
  return response;
}
async function staff(method, path, body, type) {
  const url = new URL(path, state.url);
  const headers = { cookie: state.cookie, origin: url.origin };
  if (method === "PATCH") headers["if-match"] = (await fetch(url, { headers })).headers.get("etag");
  if (body !== undefined) headers["content-type"] = type ?? (method === "PATCH" ? "application/merge-patch+json" : "application/json");
  const content = body === undefined || type !== undefined ? body : JSON.stringify(body);
  return answered(await fetch(url, { method, headers, body: content }), `${method} ${path}`);
}
const json = async (response) => (response.status === 204 ? undefined : response.json());
const pathOf = (path) => path.replace(/\{([^}]+)\}/g, (_, name) => state.examinations[name].id);

const commands = {
  async enrol(url, link, address) {
    Object.assign(state, { url });
    const secret = new URL(link).hash.slice(1);
    const withLink = async (path, body) =>
      answered(await fetch(new URL(path, url), { method: "POST", headers: { authorization: `Bearer ${secret}`, "content-type": "application/json" }, body: JSON.stringify(body) }), path);
    await withLink("/v1/sign-in-link/password", { password: PASSWORD });
    const { secret: key } = await (await withLink("/v1/sign-in-link/enrollment", {})).json();
    let step = stepNow();
    await withLink("/v1/sign-in-link/enrollment/confirmation", { code: codeAt(key, step) });
    while (stepNow() <= step) await sleep(500);
    step = stepNow();
    const response = await answered(await fetch(new URL("/v1/sign-in", url), { method: "POST", headers: { "content-type": "application/json", origin: new URL(url).origin }, body: JSON.stringify({ email_address: address, password: PASSWORD, code: codeAt(key, step) }) }), "the sign-in");
    state.cookie = response.headers.getSetCookie().map((each) => each.split(";")[0]).find((each) => each.startsWith(COOKIE));
    Object.assign(state, { key, address, step });
    console.log(`${address} is signed in`);
  },
  async import(file) {
    const { content } = await json(await staff("POST", "/v1/packages", readFileSync(file), "application/zip"));
    state.tests = { ...state.tests, ...Object.fromEntries(content.filter(({ kind }) => kind === "test").map((test) => [test.qti_identifier, test])) };
    console.log(`imported ${content.length} content objects, the tests ${Object.keys(state.tests).join(", ")}`);
  },
  async draft(name, test, candidates, settings = "{}") {
    const { id, version } = state.tests[test];
    const at = (seconds) => new Date(Date.now() + seconds * 1000).toISOString();
    const examination = await json(await staff("POST", "/v1/examinations", { title: name, test: id, test_version: version, opens_at: at(-60), closes_at: at(7200), attempt_limit: 1, ...JSON.parse(settings) }));
    state.examinations[name] = { id: examination.id };
    const records = [];
    for (let number = 1; number <= Number(candidates); number++) {
      records.push(await json(await staff("POST", "/v1/candidate-records", { name: ["Ani Wulandari", "Budi Santoso", "Citra Lestari", "Dewi Anggraini"][number - 1] ?? `Candidate ${number}`, reference: `${name}-${number}` })));
    }
    await staff("POST", `/v1/examinations/${examination.id}/entries`, { candidate_records: records.map((record) => record.id) });
    console.log(`the draft ${name} is ${examination.id}`);
  },
  settings(name, directory, settings) {
    const letters = "0123456789abcdefghjkmnpqrstvwxyz";
    const bits = [...state.examinations[name].id.split("_")[1]].reduce((sum, letter) => sum * 32n + BigInt(letters.indexOf(letter)), 0n);
    const uuid = bits.toString(16).padStart(32, "0").replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, "$1-$2-$3-$4-$5");
    writeFileSync(`${directory}/${uuid}.json`, settings);
    console.log(`${uuid} is told ${settings}`);
  },
  async keys(name, ...keys) {
    const { id } = state.examinations[name];
    const examination = await json(await staff("PATCH", `/v1/examinations/${id}`, { browser_exam_keys: keys }));
    console.log(`${name} lists ${examination.browser_exam_keys.join(", ")}`);
  },
  async publish(name) {
    const { id } = state.examinations[name];
    await staff("POST", `/v1/examinations/${id}/publication`);
    const { data } = await json(await staff("GET", `/v1/examinations/${id}/access-codes`));
    const examination = await json(await staff("GET", `/v1/examinations/${id}`));
    Object.assign(state.examinations[name], { entries: data, examination });
    console.log(`${name} is published, with the Config Key ${examination.config_key ?? "none"} and ${data.length} entries`);
  },
  async configuration(name, file) {
    const response = await staff("GET", `/v1/examinations/${state.examinations[name].id}/safe-exam-browser-configuration`);
    writeFileSync(file, Buffer.from(await response.arrayBuffer()));
    console.log(`${file}: ${response.headers.get("content-type")} ${response.headers.get("content-disposition")}`);
  },
  async admit(name) {
    console.log(JSON.stringify(await json(await staff("POST", `/v1/examinations/${state.examinations[name].id}/admission`))));
  },
  code(name, candidate) {
    const codes = state.examinations[name].entries.map((entry) => entry.access_code);
    console.log(codes[Number(candidate) - 1]);
  },
  /** Each code is accepted once, and one that is about to end may come too late. */
  async authenticator() {
    while (stepNow() <= state.step || Date.now() % 30_000 > 20_000) await sleep(300);
    state.step = stepNow();
    console.log(codeAt(state.key, state.step));
  },
  async enter(name, candidate) {
    const entry = state.examinations[name].entries[Number(candidate) - 1];
    const answer = await answered(await fetch(new URL("/v1/entry", state.url), { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ access_code: entry.access_code }) }), "the entry");
    entry.token = (await answer.json()).entry_token;
    console.log(`${entry.name}, ${entry.reference}, is at the door`);
  },
  async begin(name, candidate) {
    const entry = state.examinations[name].entries[Number(candidate) - 1];
    await answered(await fetch(new URL("/v1/entry/attempts", state.url), { method: "POST", headers: { authorization: `Bearer ${entry.token}` } }), "the start");
    console.log(`${entry.name}, ${entry.reference}, writes`);
  },
  field(name, member) {
    console.log(state.examinations[name].examination?.[member] ?? state.examinations[name][member]);
  },
};
for (const [command, path] of [["suspend", "suspension"], ["resume", "resumption"], ["admit-one", "admission"]]) {
  commands[command] = async (name, candidate) => {
    const { id, entries } = state.examinations[name];
    const entry = entries[Number(candidate) - 1];
    console.log(JSON.stringify(await json(await staff("POST", `/v1/examinations/${id}/entries/${entry.entry ?? entry.id}/${path}`))));
  };
}
for (const method of ["get", "post", "patch", "delete"]) {
  commands[method] = async (path, body) => {
    const answer = await staff(method.toUpperCase(), pathOf(path), body === undefined ? undefined : JSON.parse(body));
    console.log((await answer.text()) || answer.status);
  };
}

const [command, ...given] = process.argv.slice(2);
try {
  await commands[command](...given);
} catch (error) {
  console.error(`${command} ${given.join(" ").slice(0, 200)}: ${error.message}${error.cause ? ` (${error.cause})` : ""}`);
  process.exitCode = 1;
}
keep();
