// What staff do for the scenarios, over the API: an examination of a package,
// its entries and codes, and what the platform and the kernel hold afterwards.
import { execFileSync } from "node:child_process";
import { createHmac, randomUUID } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
  statSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

export { sleep };
export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const WORK = process.env.PHONES_WORK ?? "/tmp/phones";
export const installation = JSON.parse(readFileSync(`${WORK}/installation.json`, "utf8"));
/** The services themselves, past the line that a scenario cuts. */
const KERNEL = "http://127.0.0.1:18080";
const PLATFORM = "http://127.0.0.1:18082";
const PASSPHRASE = "kuda laut membaca peta tua";
const COOKIE = "__Host-provatia-staff-session";
const STAFF = `${WORK}/staff.json`;

function codeAt(key, step) {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const letter of key.replace(/[\s=]/g, "").toUpperCase()) {
    bits += alphabet.indexOf(letter).toString(2).padStart(5, "0");
  }
  const bytes = Buffer.from(bits.match(/.{8}/g).map((byte) => parseInt(byte, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(step));
  const digest = createHmac("sha1", bytes).update(counter).digest();
  const offset = digest[19] & 15;
  return String((digest.readUInt32BE(offset) & 0x7fffffff) % 1e6).padStart(6, "0");
}

async function signIn() {
  let held = existsSync(STAFF) ? JSON.parse(readFileSync(STAFF, "utf8")) : undefined;
  if (held === undefined) {
    const link = async (path, body) => {
      const answer = await fetch(new URL(path, PLATFORM), {
        method: "POST",
        headers: {
          authorization: `Bearer ${new URL(installation.invitation).hash.slice(1)}`,
          "content-type": "application/json",
        },
        body: JSON.stringify(body),
      });
      const text = await answer.text();
      if (!answer.ok) throw new Error(`${path}: ${answer.status} ${text}`);
      return text === "" ? undefined : JSON.parse(text);
    };
    await link("/v1/sign-in-link/password", { password: PASSPHRASE });
    const { secret: key } = await link("/v1/sign-in-link/enrollment", {});
    const step = Math.floor(Date.now() / 30000) - 1;
    await link("/v1/sign-in-link/enrollment/confirmation", { code: codeAt(key, step) });
    held = { key, step };
  }
  while (Math.floor(Date.now() / 30000) <= held.step) await sleep(500);
  const step = Math.floor(Date.now() / 30000);
  const answer = await fetch(new URL("/v1/sign-in", PLATFORM), {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      email_address: installation.administrator,
      password: PASSPHRASE,
      code: codeAt(held.key, step),
    }),
  });
  if (!answer.ok) throw new Error(`sign-in: ${answer.status} ${await answer.text()}`);
  const cookie = answer.headers
    .getSetCookie()
    .map((header) => header.split(";")[0])
    .find((pair) => pair.startsWith(COOKIE));
  held = { ...held, step, cookie };
  writeFileSync(STAFF, JSON.stringify(held));
  return held;
}

let session;
export async function asStaff(method, path, body, more = {}) {
  session ??= existsSync(STAFF) ? JSON.parse(readFileSync(STAFF, "utf8")) : await signIn();
  if (session.cookie === undefined) session = await signIn();
  const url = new URL(path, PLATFORM);
  const client = { cookie: session.cookie, origin: new URL(installation.platform).origin };
  let tag;
  if (method === "PATCH") tag = (await fetch(url, { headers: client })).headers.get("etag");
  const isFile = body instanceof Uint8Array;
  const type = isFile
    ? "application/zip"
    : method === "PATCH"
      ? "application/merge-patch+json"
      : "application/json";
  const answer = await fetch(url, {
    method,
    headers: {
      ...client,
      ...(body === undefined ? {} : { "content-type": type }),
      ...(tag ? { "if-match": tag } : {}),
      ...more,
    },
    body: body === undefined ? undefined : isFile ? body : JSON.stringify(body),
  });
  if (answer.status === 401) {
    session = await signIn();
    return asStaff(method, path, body, more);
  }
  const text = await answer.text();
  if (!answer.ok) throw new Error(`${method} ${path}: ${answer.status} ${text}`);
  return text === "" ? undefined : JSON.parse(text);
}

export function sql(database, query) {
  return execFileSync(
    "psql",
    ["-h", "127.0.0.1", "-p", "5433", "-U", "provatia", "-d", `${process.env.PHONES_DATABASES ?? "phones"}_${database}`, "-At", "-F", " | ", "-c", query],
    { env: { ...process.env, PGPASSWORD: "provatia" }, encoding: "utf8" },
  ).trim();
}

const NAMESPACES = `xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd"`;
const SCORE = `<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>0</qti-value></qti-default-value></qti-outcome-declaration>`;
const MATCH = `<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>`;
const HUMAN = `<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>`;

/** Items, each as the package of `pack` holds them. */
export const item = {
  choice: (prompt, options, correct = 1, { lang = "id", max = 1, attributes = "", before = "", files } = {}) => ({
    lang,
    files,
    xml: `
  <qti-response-declaration identifier="RESPONSE" cardinality="${max === 1 ? "single" : "multiple"}" base-type="identifier"><qti-correct-response><qti-value>C${correct}</qti-value></qti-correct-response></qti-response-declaration>
  ${SCORE}
  <qti-item-body>${before}<qti-choice-interaction response-identifier="RESPONSE" max-choices="${max}" ${attributes}><qti-prompt>${prompt}</qti-prompt>${options.map((option, index) => `<qti-simple-choice identifier="C${index}">${option}</qti-simple-choice>`).join("")}</qti-choice-interaction></qti-item-body>
  ${MATCH}`,
  }),
  text: (prompt, correct = "besi", { lang = "id", attributes = "", length = 20 } = {}) => ({
    lang,
    xml: `
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"><qti-correct-response><qti-value>${correct}</qti-value></qti-correct-response></qti-response-declaration>
  ${SCORE}
  <qti-item-body><p>${prompt} <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="${length}" ${attributes}/></p></qti-item-body>
  ${MATCH}`,
  }),
  essay: (prompt, { lang = "id", attributes = "", before = "" } = {}) => ({
    lang,
    xml: `
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  ${HUMAN}
  <qti-item-body>${before}<qti-extended-text-interaction response-identifier="RESPONSE" ${attributes}><qti-prompt>${prompt}</qti-prompt></qti-extended-text-interaction></qti-item-body>`,
  }),
  spoken: (prompt, prepare = 3, speak = 5, { lang = "id" } = {}) => ({
    lang,
    files: ["modules/recording.js"],
    xml: `
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
  ${HUMAN}
  <qti-item-body><p>${prompt}</p><qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="${prepare}" data-response-seconds="${speak}"><qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction></qti-item-body>`,
  }),
  raw: (xml, { lang = "id", files } = {}) => ({ lang, xml, files }),
};
/** The files a package of spoken items needs. */
export const spokenFiles = {
  "modules/recording.js": `${ROOT}/crates/provatia-authoring/src/questions/recording.js`,
};

export function zip(directory) {
  return new Uint8Array(
    execFileSync("zip", ["-q", "-r", "-", "."], { cwd: directory, maxBuffer: 256 * 1024 * 1024 }),
  );
}

/** A package of `parts`, each { items: { KEY: item }, navigation, limits }. */
export function pack({ parts, limits = "", files = {}, title = "Latihan" }) {
  const id = `phones-${randomUUID().slice(0, 8)}`;
  mkdirSync(`${WORK}/packages`, { recursive: true });
  const directory = mkdtempSync(join(WORK, "packages", `${id}-`));
  mkdirSync(join(directory, "items"), { recursive: true });
  const resources = [];
  const dependencies = [];
  const body = parts
    .map((part, index) => {
      const references = Object.entries(part.items)
        .map(([key, each]) => {
          const href = `items/${key.toLowerCase()}.xml`;
          writeFileSync(
            join(directory, href),
            `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item ${NAMESPACES} identifier="${id}-${key.toLowerCase()}" title="${each.title ?? key}" adaptive="false" time-dependent="false" xml:lang="${each.lang}">${each.xml}
</qti-assessment-item>`,
          );
          resources.push(
            `<resource identifier="${key}" type="imsqti_item_xmlv3p0" href="${href}"><file href="${href}"/>${(each.files ?? []).map((file) => `<file href="${file}"/>`).join("")}</resource>`,
          );
          dependencies.push(`<dependency identifierref="${key}"/>`);
          return `<qti-assessment-item-ref identifier="${key}" href="${href}">${each.limits ?? ""}</qti-assessment-item-ref>`;
        })
        .join("");
      return `<qti-test-part identifier="${part.id ?? `P${index + 1}`}" navigation-mode="${part.navigation ?? "nonlinear"}" submission-mode="individual">${part.limits ?? ""}<qti-assessment-section identifier="S${index + 1}" title="${part.title ?? `Bagian ${index + 1}`}" visible="true">${references}</qti-assessment-section></qti-test-part>`;
    })
    .join("");
  writeFileSync(
    join(directory, "test.xml"),
    `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test ${NAMESPACES} identifier="${id}" title="${title}"><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>${limits}${body}<qti-outcome-processing><qti-set-outcome-value identifier="SCORE"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value></qti-outcome-processing></qti-assessment-test>`,
  );
  for (const [path, from] of Object.entries(files)) {
    mkdirSync(dirname(join(directory, path)), { recursive: true });
    if (typeof from === "string") cpSync(from, join(directory, path));
    else writeFileSync(join(directory, path), from);
  }
  writeFileSync(
    join(directory, "imsmanifest.xml"),
    `<?xml version="1.0" encoding="UTF-8"?>
<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd" identifier="${id}-package"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources><resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/>${dependencies.join("")}</resource>${resources.join("")}</resources></manifest>`,
  );
  const archive = zip(directory);
  rmSync(directory, { recursive: true });
  return archive;
}

/** Publishes an examination of the test `name` of `archive`, or its first. */
export async function publish(archive, settings = {}, { count = 1, needs, name, record = {} } = {}) {
  const imported = await asStaff("POST", "/v1/packages", archive);
  const test = imported.content.find(
    (content) => content.kind === "test" && (name === undefined || content.qti_identifier === name),
  );
  if (test === undefined) {
    throw new Error(`no test: ${JSON.stringify(imported.content.map(({ kind, qti_identifier: id }) => [kind, id]))}`);
  }
  const now = Date.now();
  const examination = await asStaff("POST", "/v1/examinations", {
    title: `Tryout ${randomUUID().slice(0, 4)}`,
    test: test.id,
    test_version: test.version,
    opens_at: new Date(now - 600_000).toISOString(),
    closes_at: new Date(now + 7_200_000).toISOString(),
    attempt_limit: 1,
    admitted_by: "automatic",
    ...settings,
  });
  const records = [];
  for (let number = 0; number < count; number += 1) {
    const { id } = await asStaff("POST", "/v1/candidate-records", {
      name: `Sari ${number + 1}`,
      reference: `P-${randomUUID().slice(0, 8)}`,
      ...record,
    });
    records.push(id);
    if (needs) {
      await asStaff("PATCH", `/v1/candidate-records/${id}`, {
        access_needs: { breaks: false, interface_languages: [], active: [], offered: [], ...needs },
      });
    }
  }
  await asStaff("POST", `/v1/examinations/${examination.id}/entries`, { candidate_records: records });
  await asStaff("POST", `/v1/examinations/${examination.id}/publication`);
  const { data } = await asStaff("GET", `/v1/examinations/${examination.id}/access-codes`);
  return {
    id: examination.id,
    entries: data.map((entry) => ({ entry: entry.entry, code: entry.access_code })),
  };
}

const entryPath = (examination, index) =>
  `/v1/examinations/${examination.id}/entries/${examination.entries[index].entry}`;
export const entryOf = (examination, index = 0) => asStaff("GET", entryPath(examination, index));
export const onEntry = (examination, action, body, index = 0) =>
  asStaff("POST", `${entryPath(examination, index)}/${action}`, body);

/** What the kernel holds of the newest attempt: its state, and each response. */
export function held(attempt = sql("kernel", "select attempt_id from attempts order by created_at desc limit 1")) {
  const [state, change] = sql("kernel", `select state, position_change from attempts where attempt_id='${attempt}'`).split(" | ");
  const rows = sql(
    "kernel",
    `select plan_index, revision, session from item_sessions where attempt_id='${attempt}' order by plan_index`,
  );
  const responses = {};
  for (const row of rows.split("\n").filter(Boolean)) {
    const [index, revision, ...rest] = row.split(" | ");
    responses[index] = { revision: Number(revision), given: JSON.parse(rest.join(" | ")).state.responses };
  }
  return { attempt, state, change, responses };
}

/** Changes the line between the phone and the services; see line.mjs. */
export async function line(settings) {
  const query = new URLSearchParams(Object.entries(settings).map(([name, value]) => [name, String(value)]));
  await fetch(`http://127.0.0.1:9999/set?${query}`);
}

/** A tone of `seconds`, as a WAV of 8 kHz. */
export function tone(seconds, hertz = 440) {
  const rate = 8000;
  const samples = seconds * rate;
  const wav = Buffer.alloc(44 + samples * 2);
  wav.write("RIFF", 0); wav.writeUInt32LE(36 + samples * 2, 4); wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(rate, 24); wav.writeUInt32LE(rate * 2, 28); wav.writeUInt16LE(2, 32); wav.writeUInt16LE(16, 34);
  wav.write("data", 36); wav.writeUInt32LE(samples * 2, 40);
  for (let at = 0; at < samples; at += 1) wav.writeInt16LE(Math.round(9000 * Math.sin((2 * Math.PI * hertz * at) / rate)), 44 + at * 2);
  return wav;
}

/** Keeps the files the object store holds of the newest attempt beside the pictures, and says what they are. */
export function saveFiles(phone) {
  const references = [...new Set(JSON.stringify(held().responses).match(/fil_[a-z0-9]+/g) ?? [])];
  for (const [index, reference] of references.entries()) {
    const path = execFileSync("find", [`${WORK}/objects`, "-name", reference], { encoding: "utf8" }).trim().split("\n")[0];
    if (!path) {
      phone.note(`no file ${reference}`);
      continue;
    }
    phone.note(`file ${index}: ${execFileSync("file", ["-b", path], { encoding: "utf8" }).trim()}, ${statSync(path).size} bytes`, sql("kernel", "select media_type from candidate_files order by file_id desc limit 1"));
    execFileSync("cp", [path, `${phone.pictures}/${phone.prefix}${index}.m4a`]);
  }
  if (references.length === 0) phone.note("no file in the responses of the attempt");
}
