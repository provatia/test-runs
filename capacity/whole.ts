/**
 * An examination from its entries to its released results, on services with
 * no limit but the machine's: `node whole.ts <candidates>`. What each step
 * takes, uses, and holds in memory shows what grows with the examination.
 */
import { request } from "node:http";
import { join } from "node:path";
import { text } from "node:stream/consumers";

import {
  importPackage,
  testStaffSession,
} from "../tools/platform-testing/src/staff-session.ts";
import {
  generatedPackage,
  type GeneratedTest,
} from "../performance/lib/generated-test.ts";
import { publishExamination } from "../performance/lib/platform.ts";
import {
  addresses,
  type Attempt,
  type Changes,
  FILES,
  limit,
  load,
  measured,
  peak,
  print,
  query,
  readLines,
  say,
  sleep,
  statements,
  up,
  uuidOf,
  writeLines,
} from "./lib.ts";

export const SERVICES = ["kernel-1", "kernel-2", "platform", "platform-2"];
export const WATCHED = [...SERVICES, "postgres", "platform-postgres"];

/** An answer, as it was read. */
interface Answered {
  readonly status: number;
  readonly etag: string | undefined;
  readonly body: string;
}

/** Sends a request, and waits for its answer however long it takes. */
async function ask(
  method: string,
  url: URL,
  headers: Readonly<Record<string, string>>,
  body?: string,
): Promise<Answered> {
  return new Promise((resolve, reject) => {
    const length = body === undefined ? 0 : Buffer.byteLength(body);
    const asked = request(
      url,
      { method, headers: { ...headers, "content-length": String(length) } },
      (answer) => {
        text(answer).then((read) => {
          resolve({
            status: answer.statusCode ?? 0,
            etag: answer.headers.etag,
            body: read,
          });
        }, reject);
      },
    );
    asked.on("error", reject);
    asked.end(body);
  });
}

/** The answer to a request of the staff, however long it takes. */
export async function staff<Value>(
  method: string,
  path: string,
  body?: unknown,
  { allowed = [] as readonly number[], origin = "http://127.0.0.1:8183" } = {},
): Promise<Value> {
  const url = new URL(path, origin);
  const headers: Record<string, string> = {
    cookie: testStaffSession(),
    origin: "http://127.0.0.1:8183",
  };
  if (method === "PATCH") {
    const { etag = "*" } = await ask("GET", url, headers);
    headers["if-match"] = etag;
    headers["content-type"] = "application/merge-patch+json";
  } else if (body !== undefined) {
    headers["content-type"] = "application/json";
  }
  const { status, body: read } = await ask(
    method,
    url,
    headers,
    body === undefined ? undefined : JSON.stringify(body),
  );
  if ((status < 200 || status > 299) && !allowed.includes(status)) {
    throw new Error(
      `${method} ${path}: ${String(status)} ${read.slice(0, 500)}`,
    );
  }
  return (read === "" ? undefined : JSON.parse(read)) as Value;
}

/** Starts the services, without limits but of memory, and signs in. */
export async function prepared(changes: Changes = {}): Promise<void> {
  await up(SERVICES, {
    ...changes,
    variables: {
      PG_MAX_CONNECTIONS: "300",
      PG_LIBRARIES: "pg_stat_statements",
      PG_SHARED_BUFFERS: "1GB",
      PG_EFFECTIVE_CACHE_SIZE: "3GB",
      PLATFORM_PG_SHARED_BUFFERS: "512MB",
      PLATFORM_PG_EFFECTIVE_CACHE_SIZE: "1500MB",
      ...changes.variables,
    },
  });
  const all = { cpus: 4, cpuset: "0-3" };
  for (const service of SERVICES) {
    // What the guide gives an instance.
    const mebibytes = service.startsWith("kernel") ? 2022 : 1024;
    await limit(service, { ...all, mebibytes });
  }
  await limit("postgres", { ...all, mebibytes: 4096 });
  await limit("platform-postgres", { ...all, mebibytes: 2048 });
  await query("CREATE EXTENSION pg_stat_statements");
  await query("CREATE EXTENSION pg_stat_statements", "platform-postgres");
  // It signs in an administrator, whose session `staff` uses.
  await publishExamination(1);
}

/** What `work` took and used, under `name`. */
export async function step<T>(
  name: string,
  work: () => Promise<T>,
  say_more: (result: T) => unknown = () => undefined,
): Promise<T> {
  for (const service of ["postgres", "platform-postgres"] as const) {
    await query("SELECT pg_stat_statements_reset()", service);
  }
  await peak.reset(SERVICES);
  const { result, seconds, used } = await measured(WATCHED, work);
  print("step", {
    name,
    seconds,
    peak_mebibytes: await peak.read(SERVICES),
    found: say_more(result),
    used,
  });
  for (const service of ["postgres", "platform-postgres"] as const) {
    for (const row of await statements(6, service)) {
      print(`statement of ${name} in ${service}`, row);
    }
  }
  return result;
}

/** What an import stored. */
interface Stored {
  readonly kind: string;
  readonly id: string;
  readonly version: number;
}

/** A page of a list. */
interface Page<Row> {
  readonly data: readonly Row[];
  readonly next_cursor?: string;
}

/** An examination with its candidates, each named by the number it has. */
export interface Opened {
  readonly id: string;
  /** The file of the candidates, each with an access code. */
  readonly candidates: string;
  readonly item: { readonly id: string; readonly version: number };
}

/**
 * Publishes an examination of `test` with `count` candidates, each `inRoom`
 * of them in a room of their own, where that is given.
 */
export async function publish(
  count: number,
  test: GeneratedTest,
  settings: Readonly<Record<string, unknown>>,
  inRoom?: number,
): Promise<Opened> {
  const { content } = await importPackage(generatedPackage(test));
  const offered = content.find((stored: Stored) => stored.kind === "test");
  const item = content.find((stored: Stored) => stored.kind === "item");
  const { id } = await staff<{ id: string }>("POST", "/v1/examinations", {
    title: "National",
    test: offered?.id,
    test_version: offered?.version,
    opens_at: new Date(Date.now() - 60_000).toISOString(),
    closes_at: new Date(Date.now() + 6 * 3_600_000).toISOString(),
    attempt_limit: 1,
    admitted_by: "automatic",
    ...settings,
  });
  const examination = `/v1/examinations/${id}`;
  await step(`enter ${String(count)} by lists`, async () => {
    for (let first = 0; first < count; first += 1000) {
      const listed = Math.min(1000, count - first);
      await staff("POST", `${examination}/entries/import`, {
        candidates: Array.from({ length: listed }, (_, index) => ({
          reference: `${id.slice(-6)}-${String(first + index).padStart(6, "0")}`,
          name: `Candidate ${String(first + index)}`,
          ...(inRoom === undefined
            ? {}
            : { room: `Room ${String(Math.floor((first + index) / inRoom))}` }),
        })),
      });
    }
  });
  await step("publish", () => staff("POST", `${examination}/publication`));
  const codes = await step("read the access codes", () =>
    pages<{ access_code: string }>(`${examination}/access-codes`),
  );
  return {
    id,
    candidates: writeLines(
      join(FILES, `${id}.jsonl`),
      codes.map(({ access_code }) => ({ access_code })),
    ),
    item: { id: item?.id ?? "", version: item?.version ?? 1 },
  };
}

/** Every row of the list at `path`. */
export async function pages<Row>(path: string): Promise<Row[]> {
  const rows: Row[] = [];
  let cursor = "";
  for (;;) {
    const page = await staff<Page<Row>>("GET", `${path}?limit=100${cursor}`);
    rows.push(...page.data);
    if (page.next_cursor === undefined) {
      return rows;
    }
    cursor = `&cursor=${encodeURIComponent(page.next_cursor)}`;
  }
}

/** The candidates of `candidates` come and start, over `seconds`. */
export async function arrive(
  candidates: string,
  seconds: number,
  journey: Readonly<Record<string, unknown>> = {},
): Promise<string> {
  const output = `${candidates}.started`;
  await step(
    `arrive within ${String(seconds)} s`,
    async () =>
      load({
        mode: "journeys",
        kernel: await kernels(),
        platform: await platforms(),
        input: candidates,
        output,
        threads: 1,
        journey: {
          steps: ["enter", "follow", "start", "item", "state"],
          within_seconds: seconds,
          give_up_seconds: 900,
          ...journey,
        },
      }),
    ({ answers }) => answers,
  );
  return output;
}

export async function kernels(): Promise<string[]> {
  return [...(await addresses("kernel-1")), ...(await addresses("kernel-2"))];
}

export async function platforms(): Promise<string[]> {
  return [...(await addresses("platform")), ...(await addresses("platform-2"))];
}

/** Waits until `sql` on the platform's database gives `expected`. */
export async function until(
  sql: string,
  expected: string,
  seconds: number,
  every = 1000,
): Promise<boolean> {
  const last = Date.now() + seconds * 1000;
  for (;;) {
    const [[found = ""] = []] = await query(sql, "platform-postgres");
    if (found === expected) {
      return true;
    }
    if (Date.now() > last) {
      say(`${sql}: still ${found}, not ${expected}`);
      return false;
    }
    await sleep(every);
  }
}

/** The answer of the staff's download at `path`: its bytes and its time. */
async function download(path: string) {
  const began = performance.now();
  const answer = await fetch(new URL(path, "http://127.0.0.1:8183"), {
    headers: { cookie: testStaffSession() },
  });
  let bytes = 0;
  let first = 0;
  let problem = "";
  try {
    for await (const part of answer.body ?? []) {
      first ||= performance.now() - began;
      bytes += (part as Uint8Array).length;
    }
  } catch (error) {
    problem = String(error);
  }
  return {
    status: answer.status,
    bytes,
    first_ms: Math.round(first),
    ms: Math.round(performance.now() - began),
    problem,
  };
}

/** The time of the answer to `path`, five times. */
async function timed(path: string) {
  const times: number[] = [];
  for (let time = 0; time < 5; time += 1) {
    const began = performance.now();
    await staff("GET", path);
    times.push(Math.round(performance.now() - began));
  }
  return times;
}

async function whole(count: number): Promise<void> {
  await prepared();
  const items = 100;
  const { id, candidates, item } = await publish(
    count,
    { items },
    {
      candidates_read: "score",
      rank: { outcomes: ["SCORE"], shown_to_candidates: true },
    },
  );
  const examination = `/v1/examinations/${id}`;
  const started = await arrive(candidates, Math.ceil(count / 250));
  const attempts = `${started}.attempts`;
  writeLines(attempts, readLines<Attempt>(started));
  await step(
    "save an answer each",
    async () =>
      load({
        mode: "saves",
        kernel: await kernels(),
        input: attempts,
        output: attempts,
        connections: 32,
        rounds: 1,
      }),
    ({ answers }) => answers,
  );
  const ended = `SELECT count(*) FROM entry_attempts JOIN entries USING (organization_id, entry_id)
    WHERE examination_id = '${uuidOf(id)}' AND completed_at IS NOT NULL`;
  await step(
    "end every attempt, and follow",
    async () => {
      const loaded = await load({
        mode: "requests",
        kernel: await kernels(),
        connections: 32,
        input: writeLines(
          join(FILES, "ends.jsonl"),
          readLines<Attempt>(attempts).map(({ id: attempt, token }) => ({
            method: "POST",
            path: `/v1/attempts/${attempt}/end`,
            bearer: token,
          })),
        ),
      });
      const began = performance.now();
      const all = await until(ended, String(count), 3600);
      return {
        answers: loaded.answers,
        all,
        followed_after_s: (performance.now() - began) / 1000,
      };
    },
    (found) => found,
  );
  await step("the ranks settle", () => sleep(45_000));
  await step(
    "read the first page of the results",
    () => timed(`${examination}/results`),
    (found) => found,
  );
  const page = await staff<Page<unknown>>("GET", `${examination}/results`);
  await step(
    "read the examination",
    () => timed(examination),
    (found) => found,
  );
  say(`a page of results holds ${String(JSON.stringify(page).length)} bytes`);
  await step(
    "export the results",
    () => download(`${examination}/results/export`),
    (found) => found,
  );
  await step(
    "close",
    () => staff<{ state: string }>("POST", `${examination}/close`),
    ({ state }) => state,
  );
  await step(
    "count what a release would do",
    async () => {
      const found = await staff<Record<string, unknown>>(
        "GET",
        `${examination}/release`,
      );
      return JSON.stringify(found).length;
    },
    (bytes) => ({ bytes }),
  );
  // The first item gives its point for another answer.
  const corrected = generatedPackage({ items, firstKey: "ChoiceB" });
  const { content } = await importPackage(corrected);
  const changed = content.find(
    (stored: Stored) =>
      stored.id === item.id && stored.version !== item.version,
  );
  say(`the item was ${JSON.stringify(item)} and is ${JSON.stringify(changed)}`);
  if (changed !== undefined) {
    await step("rescore", async () => {
      await staff("POST", `${examination}/rescoring`, {
        item: changed.id,
        version: changed.version,
      });
      for (;;) {
        const { rescoring } = await staff<{ rescoring?: unknown }>(
          "GET",
          examination,
        );
        if (rescoring === undefined || rescoring === null) {
          return;
        }
        await sleep(1000);
      }
    });
  }
  // As the staff interface does: it counts, and names a thousand at a time.
  const { releasable_entries: releasable } = await staff<{
    releasable_entries: readonly string[];
  }>("GET", `${examination}/release`);
  const release = async (first: number, parts: number) => {
    const times: number[] = [];
    for (let part = first; part < first + parts; part += 1) {
      const entries = releasable.slice(part * 1000, (part + 1) * 1000);
      if (entries.length > 0) {
        const began = performance.now();
        await staff("POST", `${examination}/release`, { entries });
        times.push(Math.round(performance.now() - began));
      }
    }
    return times;
  };
  await step(
    "release the first thousand",
    () => release(0, 1),
    (ms) => ({ ms, of: releasable.length }),
  );
  await step(
    "release the next five thousand",
    () => release(1, 5),
    (ms) => ({ ms }),
  );
  await step("release the others in one request", () =>
    staff("POST", `${examination}/release`),
  );
  await step("after the release", () => sleep(30_000));
  await step(
    "export the released results",
    () => download(`${examination}/results/export`),
    (found) => found,
  );
  // Everybody reads the result within a few minutes of the release.
  await step(
    "every candidate reads the result",
    async () =>
      load({
        mode: "journeys",
        kernel: await kernels(),
        platform: await platforms(),
        input: candidates,
        journey: {
          steps: ["enter", "result"],
          within_seconds: Math.ceil(count / 250),
          give_up_seconds: 600,
        },
      }),
    ({ answers }) => answers,
  );
  print("sizes", {
    kernel: await sizes("postgres"),
    platform: await sizes("platform-postgres"),
  });
}

async function sizes(service: "postgres" | "platform-postgres") {
  return query(
    `SELECT relname, pg_total_relation_size(oid) FROM pg_class
     WHERE relkind = 'r' AND relnamespace = 'public'::regnamespace
     ORDER BY 2 DESC LIMIT 14`,
    service,
  );
}

const [, script = "", name = ""] = process.argv;
if (script.endsWith("whole.ts")) {
  await whole(Number(name));
  say(`${name} ended`);
}
