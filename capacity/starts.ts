/**
 * How many attempts can be started in a second, and what they wait for:
 * `node starts.ts <experiment>`.
 */
import { join } from "node:path";

import { prepareDelivery, send } from "../performance/lib/kernel.ts";
import {
  addresses,
  delay,
  FILES,
  limit,
  load,
  measured,
  print,
  query,
  rounded,
  say,
  statements,
  up,
  waits,
  writeLines,
} from "./lib.ts";

const SERVICES = ["kernel-1", "kernel-2", "kernel-more", "postgres"];

/** Starts in one delivery and in many, on four instances without limits. */
async function starts(slower: number): Promise<void> {
  await up(["kernel-1", "kernel-2"], {
    more: 2,
    variables: {
      PG_MAX_CONNECTIONS: "300",
      PG_LIBRARIES: "pg_stat_statements",
    },
  });
  await query("CREATE EXTENSION pg_stat_statements");
  for (const service of SERVICES) {
    await limit(service, { cpus: 4, cpuset: "0-3" });
  }
  const kernel = [
    ...(await addresses("kernel-1")),
    ...(await addresses("kernel-2")),
    ...(await addresses("kernel-more")),
  ];
  const { credential, delivery } = await prepareDelivery({ items: 100 });
  const { test, test_version } = await send(
    credential,
    "GET",
    `/v1/deliveries/${delivery}`,
  );
  const others: string[] = [];
  while (others.length < 100) {
    const other = await send(credential, "POST", "/v1/deliveries", {
      test,
      test_version,
    });
    others.push(other["id"] as string);
  }
  if (slower > 0) {
    await delay("postgres", slower);
  }
  const count = 10_000;
  for (const [round, deliveries] of [
    [1, [delivery]],
    [2, others],
    [3, [delivery]],
    [4, others],
  ] as const) {
    await query("SELECT pg_stat_statements_reset()");
    const input = writeLines(
      join(FILES, "starts.jsonl"),
      Array.from({ length: count }, (_, index) => ({
        method: "POST",
        path: `/v1/deliveries/${deliveries[index % deliveries.length] ?? ""}/attempts`,
        bearer: credential,
        body: { candidate: `candidate-${String(round)}-${String(index)}` },
      })),
    );
    const { result, seconds, used } = await measured(SERVICES, async () => {
      const [loaded, waiting] = await Promise.all([
        load({ mode: "requests", kernel, input, connections: 128 }),
        waits(8),
      ]);
      return { loaded, waiting };
    });
    const database = used["postgres"] as { cpu_seconds: number };
    print("starts", {
      deliveries: deliveries.length,
      slower,
      answers: result.loaded.answers,
      database_ms_each: rounded((database.cpu_seconds * 1000) / count, 2),
      waiting: result.waiting,
      seconds,
      used,
    });
    for (const row of await statements(14)) {
      print(`statement of starts in ${String(deliveries.length)}`, row);
    }
  }
}

/** What a variant of the schema changes, before anything is started. */
const VARIANTS: Readonly<Record<string, string>> = {
  "as it is": "SELECT 1",
  // Of indexes that look equally cheap, PostgreSQL takes the last created.
  "open attempts indexed last": `DROP INDEX attempts_open;
    CREATE UNIQUE INDEX attempts_open ON attempts (tenant_id, delivery_id, candidate)
    WHERE state <> 'completed' AND removal_job IS NULL`,
  "no key from a plan to its attempt": `DROP INDEX attempts_open;
    CREATE UNIQUE INDEX attempts_open ON attempts (tenant_id, delivery_id, candidate)
    WHERE state <> 'completed' AND removal_job IS NULL;
    ALTER TABLE attempt_plans DROP CONSTRAINT attempt_plans_tenant_id_attempt_id_fkey`,
};

/**
 * The first examination of a new installation: everybody starts while the
 * database has no statistics of the attempts.
 */
async function first(): Promise<void> {
  for (const [variant, change] of [
    ...Object.entries(VARIANTS),
    ...Object.entries(VARIANTS).slice(0, 2),
  ]) {
    await up(["kernel-1", "kernel-2"], {
      more: 2,
      variables: {
        PG_MAX_CONNECTIONS: "300",
        PG_LIBRARIES: "pg_stat_statements",
      },
    });
    await query("CREATE EXTENSION pg_stat_statements");
    await query(change);
    for (const service of SERVICES) {
      await limit(service, { cpus: 4, cpuset: "0-3" });
    }
    const kernel = [
      ...(await addresses("kernel-1")),
      ...(await addresses("kernel-2")),
      ...(await addresses("kernel-more")),
    ];
    const { credential, delivery } = await prepareDelivery({ items: 100 });
    await query("SELECT pg_stat_statements_reset()");
    const count = 20_000;
    const input = writeLines(
      join(FILES, "first.jsonl"),
      Array.from({ length: count }, (_, index) => ({
        method: "POST",
        path: `/v1/deliveries/${delivery}/attempts`,
        bearer: credential,
        body: { candidate: `candidate-${String(index)}` },
      })),
    );
    const { result, seconds, used } = await measured(SERVICES, async () =>
      load({ mode: "requests", kernel, input, connections: 128 }),
    );
    const database = used["postgres"] as { cpu_seconds: number };
    print("first", {
      variant,
      count,
      seconds,
      database_ms_each: rounded((database.cpu_seconds * 1000) / count, 2),
      answers: result.answers,
      analysed: await query(
        "SELECT autoanalyze_count, n_live_tup FROM pg_stat_user_tables WHERE relname = 'attempts'",
      ),
      used,
    });
    for (const row of await statements(6)) {
      print(`statement of ${variant}`, row);
    }
  }
}

const EXPERIMENTS: Readonly<Record<string, () => Promise<void>>> = {
  starts: () => starts(0),
  first,
  "starts-far-from-the-database": () => starts(1),
};

const [name = ""] = process.argv.slice(2);
const experiment = EXPERIMENTS[name];
if (experiment === undefined) {
  throw new Error(`there are ${Object.keys(EXPERIMENTS).join(", ")}`);
}
await experiment();
say(`${name} ended`);
