/**
 * What gives way first as candidates save more: `node saves.ts <experiment>`.
 */
import { join } from "node:path";

import { prepareDelivery } from "../performance/lib/kernel.ts";
import {
  addresses,
  FILES,
  type Changes,
  limit,
  load,
  type Loaded,
  measured,
  print,
  profiled,
  query,
  readLines,
  rounded,
  say,
  sleep,
  startAttempts,
  statements,
  up,
  waits,
  writeLines,
} from "./lib.ts";

const KERNEL = ["kernel-1", "kernel-2"];
const WATCHED = ["kernel-1", "kernel-2", "postgres"];

/** Both instances with their attempts, on an environment as `changes` say. */
async function prepared(count: number, changes: Changes = {}, items = 100) {
  await up(KERNEL, changes);
  // The preparation is no part of what is measured, so nothing holds it up.
  for (const service of WATCHED) {
    await limit(service, { cpus: 4, cpuset: "0-3" });
  }
  const delivery = await prepareDelivery({ items });
  const kernel = [
    ...(await addresses("kernel-1")),
    ...(await addresses("kernel-2")),
    ...((changes.more ?? 0) === 0 ? [] : await addresses("kernel-more")),
  ];
  const attempts = await startAttempts(delivery, count, kernel);
  say(`${String(count)} attempts are open`);
  return { delivery, kernel, attempts };
}

/** The limits of the reference environment. */
async function asSpecified(): Promise<void> {
  await limit("kernel-1", { cpus: 0.5, cpuset: "0" });
  await limit("kernel-2", { cpus: 0.5, cpuset: "0" });
  await limit("postgres", { cpus: 1.5, cpuset: "1-2" });
}

/** The figures of a step of saves that a table shows. */
function step(
  name: Readonly<Record<string, unknown>>,
  {
    result,
    seconds,
    used,
  }: { result: Loaded; seconds: number; used: Record<string, unknown> },
  of = "save",
): void {
  const answers = result.answers[of];
  const saves = (answers?.a_second ?? 0) * result.seconds;
  const database = used["postgres"] as { cpu_seconds: number };
  const counters = used["postgres counters"] as Record<string, number>;
  const kernels = Object.entries(used)
    .filter(([service]) => service.startsWith("kernel"))
    .map(([, found]) => (found as { cpu_seconds: number }).cpu_seconds)
    .reduce((sum, cpu) => sum + cpu, 0);
  print("step", {
    ...name,
    saves_a_second: answers?.a_second,
    median_ms: answers?.median_ms,
    p99_ms: answers?.p99_ms,
    most_ms: answers?.most_ms,
    statuses: answers?.statuses,
    left_out: result.left_out,
    database_ms_each: rounded((database.cpu_seconds * 1000) / saves, 3),
    kernel_ms_each: rounded((kernels * 1000) / saves, 3),
    wal_bytes_each: Math.round((counters["wal_bytes"] ?? 0) / saves),
    images_each: rounded((counters["wal_images"] ?? 0) / saves, 3),
    load_cpus: rounded(result.own_cpu_seconds / seconds, 2),
    used,
  });
}

/** Saves at `rate`, or on `connections`, for `seconds`. */
async function saving(
  name: Readonly<Record<string, unknown>>,
  options: Readonly<Record<string, unknown>>,
  watched: readonly string[] = WATCHED,
  cpuset = "3",
): Promise<Loaded> {
  const found = await measured(watched, () =>
    load({ mode: "saves", ...options }, cpuset),
  );
  step({ ...name, ...pick(options) }, found);
  return found.result;
}

function pick(options: Readonly<Record<string, unknown>>) {
  const { rate, connections } = options;
  return { rate, connections };
}

/** Both instances of the reference environment, at a rate that grows. */
async function reference(): Promise<void> {
  const { kernel, attempts } = await prepared(3000);
  await asSpecified();
  const input = { kernel, input: attempts, output: attempts };
  await saving({ of: "warm" }, { ...input, rate: 500, seconds: 20 });
  for (const rate of [1000, 1250, 1500, 1750, 2000, 2500]) {
    await saving({ of: "two" }, { ...input, rate, seconds: 40 });
    await sleep(2000);
  }
  for (const rate of [500, 625, 750, 875, 1000, 1250]) {
    const one = { ...input, kernel: kernel.slice(0, 1) };
    await saving({ of: "one" }, { ...one, rate, seconds: 40 });
    await sleep(2000);
  }
}

/**
 * As many saves as the database takes with ever more CPU, on instances that
 * have what the database leaves.
 */
async function database(): Promise<void> {
  const more = 2;
  const { kernel, attempts } = await prepared(3000, {
    more,
    variables: { PG_MAX_CONNECTIONS: "300" },
  });
  const watched = [...WATCHED, "kernel-more"];
  const input = { kernel, input: attempts, output: attempts };
  for (const service of ["kernel-1", "kernel-2", "kernel-more"]) {
    await limit(service, { cpus: 2, cpuset: "0-1" });
  }
  for (const cpus of [0.5, 1, 1.5, 2]) {
    await limit("postgres", { cpus, cpuset: "2-3" });
    for (const connections of [32, 128]) {
      const options = { ...input, connections, seconds: 30 };
      await saving({ database_cpus: cpus }, options, watched, "0-1");
    }
  }
  // Where it is one thread of a core, and the other rests.
  await limit("postgres", { cpus: 1, cpuset: "2" });
  const alone = { ...input, connections: 64, seconds: 30 };
  await saving({ database_cpus: "one thread" }, alone, watched, "0-1");
  await limit("postgres", { cpus: 2, cpuset: "2-3" });
  const waiting = waits(20);
  const busiest = { ...input, connections: 128, seconds: 25 };
  await saving({ database_cpus: 2, of: "waits" }, busiest, watched, "0-1");
  print("waits", await waiting);
}

/** The same rate of saves over ever more attempts. */
async function spread(files: readonly string[] = []): Promise<void> {
  const most = 30_000;
  const { delivery, kernel, attempts } = await prepared(most, { files });
  for (const service of KERNEL) {
    await limit(service, { cpus: 1, cpuset: "0-1" });
  }
  await limit("postgres", { cpus: 1.5, cpuset: "2-3" });
  await query("CHECKPOINT");
  const lines = readLines(attempts);
  for (const count of [1000, 5000, 15_000, 30_000, 1000]) {
    // Those of the end, so that the last step meets others than the first.
    const chosen = join(FILES, `chosen-${String(count)}.jsonl`);
    writeLines(chosen, lines.slice(-count));
    const input = { kernel, input: chosen, output: chosen };
    await saving(
      { attempts: count, files },
      { ...input, rate: 1000, seconds: 120 },
      WATCHED,
      "0-1",
    );
  }
  print("table", {
    delivery: delivery.delivery,
    sizes: await query(
      `SELECT relname, pg_total_relation_size(oid), pg_relation_size(oid) FROM pg_class
       WHERE relname IN ('attempts', 'item_sessions', 'attempt_plans', 'attempt_trail', 'events', 'candidate_session_tokens')`,
    ),
  });
}

/** What a save, a move, and a waiting request are made of in the database. */
async function parts(): Promise<void> {
  const { kernel, attempts } = await prepared(3000, {
    variables: { PG_LIBRARIES: "pg_stat_statements" },
  });
  await query("CREATE EXTENSION pg_stat_statements");
  for (const service of KERNEL) {
    await limit(service, { cpus: 1, cpuset: "0-1" });
  }
  await limit("postgres", { cpus: 2, cpuset: "2-3" });
  const input = { kernel, input: attempts, output: attempts };
  await query("SELECT pg_stat_statements_reset()");
  await saving(
    { of: "parts" },
    { ...input, rate: 1000, seconds: 30 },
    WATCHED,
    "0-1",
  );
  for (const row of await statements()) {
    print("statement of 30,000 saves", row);
  }
}

/** Which programs and functions take the CPU of a save. */
async function profile(): Promise<void> {
  const { kernel, attempts } = await prepared(3000);
  for (const service of KERNEL) {
    await limit(service, { cpus: 1, cpuset: "0-1" });
  }
  await limit("postgres", { cpus: 2, cpuset: "2-3" });
  const input = { kernel, input: attempts, output: attempts };
  await saving({ of: "warm" }, { ...input, rate: 1000, seconds: 15 });
  await profiled("saves", 20, () =>
    saving({ of: "profile" }, { ...input, rate: 1000, seconds: 25 }),
  );
}

/** Has every connection of the kernel start anew, with the settings of now. */
async function reconnect(): Promise<void> {
  await query(
    `SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity
     WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()`,
  );
  await sleep(1500);
}

/**
 * The same saves, by turns with a plan made for each and with the plan that
 * PostgreSQL keeps for a statement, on a database of the reference
 * environment's CPUs.
 */
async function plans(): Promise<void> {
  const { kernel, attempts } = await prepared(3000, {
    more: 2,
    variables: {
      PG_LIBRARIES: "pg_stat_statements",
      PG_MAX_CONNECTIONS: "300",
    },
  });
  await query("CREATE EXTENSION pg_stat_statements");
  const watched = [...WATCHED, "kernel-more"];
  for (const service of ["kernel-1", "kernel-2", "kernel-more"]) {
    await limit(service, { cpus: 2, cpuset: "0-1" });
  }
  await limit("postgres", { cpus: 1.5, cpuset: "2-3" });
  const input = { kernel, input: attempts, output: attempts };
  for (const kept of [false, true, false, true, false, true]) {
    await query(
      kept
        ? "ALTER ROLE provatia SET plan_cache_mode = force_generic_plan"
        : "ALTER ROLE provatia RESET plan_cache_mode",
    );
    await reconnect();
    const warm = { ...input, connections: 64, seconds: 10 };
    await saving({ of: "warm", kept }, warm, watched, "0-1");
    await query("SELECT pg_stat_statements_reset()");
    const options = { ...input, connections: 64, seconds: 40 };
    await saving({ of: "plans", kept }, options, watched, "0-1");
    for (const row of await statements(9)) {
      print(`statement ${kept ? "kept" : "planned"}`, row);
    }
  }
}

/** How many relations each connection holds locked at once, and how. */
async function locked(seconds: number): Promise<string[][]> {
  await query(
    "CREATE TABLE IF NOT EXISTS looks (held bigint, shared bigint); TRUNCATE looks",
  );
  for (let look = 0; look < seconds * 4; look += 1) {
    await query(
      `INSERT INTO looks SELECT count(*), count(*) FILTER (WHERE NOT fastpath)
       FROM pg_locks WHERE locktype = 'relation' AND pid <> pg_backend_pid() GROUP BY pid`,
    );
    await sleep(250);
  }
  return query(
    `SELECT count(*), max(held), max(shared), round(avg(held), 1), round(avg(shared), 1),
            round(avg((shared > 0)::int), 3) FROM looks`,
  );
}

/**
 * What the connections wait for as many save at once, on the version of
 * PostgreSQL that `image` holds, or on the suite's.
 */
async function locks(image?: string): Promise<void> {
  const { kernel, attempts } = await prepared(3000, {
    more: 2,
    variables: {
      PG_MAX_CONNECTIONS: "300",
      ...(image === undefined ? {} : { PG_IMAGE: image }),
    },
  });
  const watched = [...WATCHED, "kernel-more"];
  for (const service of ["kernel-1", "kernel-2", "kernel-more"]) {
    await limit(service, { cpus: 2, cpuset: "0-1" });
  }
  await limit("postgres", { cpus: 2, cpuset: "2-3" });
  const input = { kernel, input: attempts, output: attempts };
  for (const kept of [false, true]) {
    await query(
      kept
        ? "ALTER ROLE provatia SET plan_cache_mode = force_generic_plan"
        : "ALTER ROLE provatia RESET plan_cache_mode",
    );
    await reconnect();
    const name = { image: image ?? "17.12", kept };
    for (const connections of [32, 128]) {
      const options = { ...input, connections, seconds: 25 };
      const waiting = waits(18);
      await saving({ of: "waits", ...name }, options, watched, "0-1");
      print("waits", { ...name, connections, found: await waiting });
    }
    const looking = locked(10);
    const options = { ...input, connections: 128, seconds: 14 };
    await saving({ of: "locks", ...name }, options, watched, "0-1");
    print("locks", { ...name, looks: await looking });
  }
}

/** PostgreSQL 18, which holds more locks without the shared table. */
const POSTGRES_18 =
  "postgres:18.7@sha256:5bf055c7e002b432aea71501b03b09c53097f68e4456a87529efb48637fae579";

/**
 * How many candidates one instance holds who work as candidates do: each
 * answers a question and moves on once a minute, with a waiting request open.
 */
async function candidates(): Promise<void> {
  const most = 16_000;
  const { kernel, attempts } = await prepared(most);
  await asSpecified();
  await limit("kernel-1", { cpus: 0.5, cpuset: "0", mebibytes: 2022 });
  const lines = readLines(attempts);
  for (const [count, following, moving] of [
    [2000, true, true],
    [4000, true, true],
    [6000, true, true],
    [8000, true, true],
    [8000, true, false],
    [8000, false, true],
    [8000, false, false],
    [12_000, true, true],
    [16_000, true, true],
  ] as const) {
    const chosen = join(FILES, `working-${String(count)}.jsonl`);
    writeLines(chosen, lines.slice(0, count));
    const every = 60;
    const found = await measured(WATCHED, () =>
      load(
        {
          mode: "examination",
          kernel: kernel.slice(0, 1),
          input: chosen,
          output: chosen,
          every_seconds: every,
          following,
          moving,
          items: 100,
          seconds: 120,
          warm_seconds: 60,
        },
        "3",
      ),
    );
    const { answers, own_cpu_seconds: own } = found.result;
    print("candidates", {
      count,
      following,
      moving,
      answers,
      load_cpus: rounded(own / found.seconds, 2),
      used: found.used,
    });
    // The later steps take up the items the candidates were left at.
    const left = readLines<{ id: string }>(chosen);
    const place = new Map(left.map((attempt) => [attempt.id, attempt]));
    lines.forEach((line, index) => {
      lines[index] = place.get((line as { id: string }).id) ?? line;
    });
    await sleep(3000);
  }
}

const EXPERIMENTS: Readonly<Record<string, () => Promise<void>>> = {
  reference,
  database,
  spread: () => spread(),
  "spread-on-disk": () => spread(["log-on-disk.yaml"]),
  parts,
  profile,
  plans,
  locks: () => locks(),
  "locks-18": () => locks(POSTGRES_18),
  candidates,
};

const [name = ""] = process.argv.slice(2);
const experiment = EXPERIMENTS[name];
if (experiment === undefined) {
  throw new Error(`there are ${Object.keys(EXPERIMENTS).join(", ")}`);
}
await experiment();
say(`${name} ended`);
