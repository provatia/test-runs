/**
 * What the end of an attempt costs, and how fast many are ended:
 * `node ends.ts <experiment>`.
 */
import { join } from "node:path";

import {
  type Delivery,
  prepareDelivery,
  type Tenant,
} from "../performance/lib/kernel.ts";
import {
  addresses,
  type Attempt,
  type Changes,
  delay,
  FILES,
  limit,
  load,
  measured,
  print,
  query,
  readLines,
  rounded,
  say,
  sleep,
  startAttempts,
  statements,
  up,
  uuidOf,
  waits,
  writeLines,
} from "./lib.ts";

const KERNEL = ["kernel-1", "kernel-2"];
const WATCHED = ["kernel-1", "kernel-2", "postgres"];

/** Attempts of a delivery of their own. */
interface Prepared {
  readonly delivery: Delivery;
  readonly attempts: string;
}

async function uncapped(): Promise<void> {
  for (const service of WATCHED) {
    await limit(service, { cpus: 4, cpuset: "0-3" });
  }
}

async function asSpecified(): Promise<void> {
  await limit("kernel-1", { cpus: 0.5, cpuset: "0" });
  await limit("kernel-2", { cpus: 0.5, cpuset: "0" });
  await limit("postgres", { cpus: 1.5, cpuset: "1-2" });
}

/**
 * `count` attempts of a test of `items`, each with an answer to every one of
 * them where `answered`.
 */
async function prepare(
  kernel: readonly string[],
  count: number,
  items: number,
  answered: boolean,
): Promise<Prepared> {
  const delivery = await prepareDelivery({ items });
  const name = `${String(items)}-${answered ? "answered" : "empty"}`;
  const attempts = await startAttempts(delivery, count, kernel, name);
  if (answered) {
    // An answer and a move of each candidate in turn, as fast as they come.
    const every = Math.max(count / 700, 0.2);
    const { answers } = await load({
      mode: "examination",
      kernel,
      input: attempts,
      output: attempts,
      every_seconds: every,
      following: false,
      items,
      seconds: every * (items + 1),
    });
    say(`answered: ${JSON.stringify(answers)}`);
  }
  const [[sessions] = []] = await query(
    `SELECT count(*) FROM item_sessions JOIN attempts USING (tenant_id, attempt_id)
     WHERE delivery_id = '${uuidOf(delivery.delivery)}'`,
  );
  say(`${name}: ${String(count)} attempts hold ${String(sessions)} sessions`);
  return { delivery, attempts };
}

/** The requests that end the attempts of the file `attempts`. */
function ends(attempts: string): string {
  return writeLines(
    join(FILES, "ends.jsonl"),
    readLines<Attempt>(attempts).map(({ id, token }) => ({
      method: "POST",
      path: `/v1/attempts/${id}/end`,
      bearer: token,
    })),
  );
}

/** What one end costs, by what the attempt holds. */
async function cost(): Promise<void> {
  await up(KERNEL, { variables: { PG_LIBRARIES: "pg_stat_statements" } });
  await query("CREATE EXTENSION pg_stat_statements");
  await uncapped();
  const kernel = [
    ...(await addresses("kernel-1")),
    ...(await addresses("kernel-2")),
  ];
  const count = 1000;
  const groups: [string, Prepared][] = [];
  for (const [items, answered] of [
    [3, false],
    [100, false],
    [100, true],
  ] as const) {
    groups.push([
      `${String(items)} items, ${answered ? "answered" : "empty"}`,
      await prepare(kernel, count, items, answered),
    ]);
  }
  await asSpecified();
  for (const [group, { attempts }] of groups) {
    await query("SELECT pg_stat_statements_reset()");
    const { result, used } = await measured(WATCHED, () =>
      load(
        {
          mode: "requests",
          kernel: kernel.slice(0, 1),
          input: ends(attempts),
          rate: 25,
        },
        "3",
      ),
    );
    const spent = (service: string) =>
      rounded(
        ((used[service] as { cpu_seconds: number }).cpu_seconds * 1000) / count,
        2,
      );
    print("end", {
      group,
      answers: result.answers,
      kernel_ms_each: spent("kernel-1"),
      database_ms_each: spent("postgres"),
      used,
    });
    for (const row of await statements(12)) {
      print(`statement of 1,000 ends of ${group}`, row);
    }
    await sleep(3000);
  }
}

/** Gives the delivery the end `at`. */
async function endAt({ credential, delivery }: Tenant & Delivery, at: Date) {
  const url = `http://127.0.0.1:8181/v1/deliveries/${delivery}`;
  const authorization = `Bearer ${credential}`;
  const read = await fetch(url, { headers: { authorization } });
  const changed = await fetch(url, {
    method: "PATCH",
    headers: {
      authorization,
      "content-type": "application/merge-patch+json",
      "if-match": read.headers.get("etag") ?? "*",
    },
    body: JSON.stringify({ ends_at: at.toISOString() }),
  });
  if (!changed.ok) {
    throw new Error(`the end was refused: ${await changed.text()}`);
  }
}

/** Waits until every attempt of `delivery` is completed, and tells how fast. */
async function completions(delivery: string, due: Date, count: number) {
  const since = due.getTime() / 1000;
  const until = Date.now() + 1_800_000;
  for (;;) {
    const [[open = ""] = []] = await query(
      `SELECT count(*) FROM attempts WHERE delivery_id = '${delivery}' AND state <> 'completed'`,
    );
    if (open === "0") {
      break;
    }
    if (Date.now() > until) {
      say(`${open} are still open`);
      break;
    }
    await sleep(2000);
  }
  const course = await query(
    `SELECT floor((extract(epoch FROM occurred_at) - ${String(since)}) / 5) * 5 AS after, count(*)
     FROM events JOIN attempts ON attempts.attempt_id = events.resource_id
     WHERE type = 'attempt.completed' AND delivery_id = '${delivery}' GROUP BY 1 ORDER BY 1`,
  );
  const [[last] = []] = await query(
    `SELECT round((extract(epoch FROM max(occurred_at)) - ${String(since)})::numeric, 1)
     FROM events JOIN attempts ON attempts.attempt_id = events.resource_id
     WHERE type = 'attempt.completed' AND delivery_id = '${delivery}'`,
  );
  return {
    count,
    last_after_s: Number(last),
    a_second: rounded(count / Number(last), 1),
    every_5_s: course.map(([after, number]) => [Number(after), Number(number)]),
  };
}

/** Ends `prepared` as its delivery's end passes, and says how it went. */
async function atOnce(
  name: Readonly<Record<string, unknown>>,
  { delivery, attempts }: Prepared,
  watched: readonly string[],
  meanwhile?: () => Promise<unknown>,
  lead = 5,
): Promise<void> {
  const count = readLines(attempts).length;
  const due = new Date(Date.now() + lead * 1000);
  await endAt(delivery, due);
  const { result, used } = await measured(watched, async () => {
    const [ended, other, waiting] = await Promise.all([
      completions(uuidOf(delivery.delivery), due, count),
      meanwhile?.(),
      sleep(lead * 1000).then(() => waits(15)),
    ]);
    return { ended, other, waiting };
  });
  print("at once", { ...name, ...result, used });
}

/** How fast the queue ends attempts, by what they hold, and by instances. */
async function worker(changes: Changes = {}, slower = 0): Promise<void> {
  await up(KERNEL, {
    ...changes,
    variables: { PG_MAX_CONNECTIONS: "300", ...changes.variables },
  });
  await uncapped();
  const kernel = [
    ...(await addresses("kernel-1")),
    ...(await addresses("kernel-2")),
  ];
  const watched = [
    ...WATCHED,
    ...((changes.more ?? 0) === 0 ? [] : ["kernel-more"]),
  ];
  const count = 2000;
  const groups: [string, Prepared][] = [
    ["3 items, empty", await prepare(kernel, count, 3, false)],
    ["100 items, answered", await prepare(kernel, count, 100, true)],
    ["3 items, empty, uncapped", await prepare(kernel, count, 3, false)],
    ["100 items, answered, uncapped", await prepare(kernel, count, 100, true)],
  ];
  if (slower > 0) {
    await delay("postgres", slower);
  }
  for (const [group, prepared] of groups) {
    await (group.endsWith("uncapped") ? uncapped() : asSpecified());
    await atOnce(
      { group, instances: 2 + (changes.more ?? 0), slower },
      prepared,
      watched,
    );
    await sleep(3000);
  }
}

/** The same, while each candidate's browser waits for the end. */
async function everyone(): Promise<void> {
  await up(KERNEL, { variables: { PG_MAX_CONNECTIONS: "300" } });
  await uncapped();
  const kernel = [
    ...(await addresses("kernel-1")),
    ...(await addresses("kernel-2")),
  ];
  const count = 3000;
  for (const [group, items, answered] of [
    ["3 items, empty", 3, false],
    ["100 items, answered", 100, true],
  ] as const) {
    await uncapped();
    const prepared = await prepare(kernel, count, items, answered);
    await asSpecified();
    // Every candidate has joined by 20 s, and the end comes at 25 s.
    const candidates = () =>
      load(
        {
          mode: "examination",
          kernel,
          input: prepared.attempts,
          every_seconds: 20,
          following: true,
          moving: false,
          items,
          seconds: 90,
        },
        "3",
      );
    await atOnce({ group, waiting: true }, prepared, WATCHED, candidates, 25);
    await sleep(3000);
  }
}

/**
 * Has each instance's worker take up to `rows` attempts at once that are due,
 * where it takes one: the claim of `migrations/0013_cross_tenant.sql` with
 * another limit, which is all the worker needs.
 */
async function claims(rows: number): Promise<void> {
  await query(`CREATE OR REPLACE FUNCTION provatia_claim_attempt_deadlines(
      claimed_at timestamptz, lease interval, running text[])
    RETURNS TABLE (tenant_id uuid, attempt_id uuid, claimed_until timestamptz, key text)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
      WITH due AS MATERIALIZED (
        SELECT longest.tenant_id, longest.attempt_id, failed
        FROM unnest(ARRAY[false, true]) AS failed
        CROSS JOIN LATERAL (
          SELECT queued.tenant_id, queued.attempt_id FROM public.attempt_deadlines AS queued
          WHERE (queued.processing_failures > 0) = failed
            AND greatest(queued.due_at, queued.claimed_until) <= claimed_at
          ORDER BY greatest(queued.due_at, queued.claimed_until)
          LIMIT greatest(CASE WHEN failed THEN 1 ELSE ${String(rows)} END
                         - cardinality(array_positions(running, failed::text)), 0)
          FOR UPDATE SKIP LOCKED
        ) AS longest
      )
      UPDATE public.attempt_deadlines AS claimed SET claimed_until = claimed_at + lease
      FROM due
      WHERE claimed.tenant_id = due.tenant_id AND claimed.attempt_id = due.attempt_id
      RETURNING claimed.tenant_id, claimed.attempt_id, claimed.claimed_until, due.failed::text
    $$`);
}

/** How fast attempts end, and others save, as each worker takes more at once. */
async function places(slower = 0): Promise<void> {
  await up(KERNEL, { variables: { PG_MAX_CONNECTIONS: "300" } });
  await uncapped();
  const kernel = [
    ...(await addresses("kernel-1")),
    ...(await addresses("kernel-2")),
  ];
  const { attempts: others } = await prepare(kernel, 1000, 3, false);
  for (const limits of ["as specified", "uncapped"]) {
    for (const rows of [1, 4, 8, 16, 1]) {
      await claims(rows);
      await uncapped();
      await delay("postgres", 0);
      const prepared = await prepare(kernel, 2000, 100, true);
      await (limits === "uncapped" ? uncapped() : asSpecified());
      await delay("postgres", slower);
      const saves = () =>
        load(
          {
            mode: "saves",
            kernel,
            input: others,
            output: others,
            rate: 300,
            seconds: 25,
          },
          "3",
        );
      await atOnce({ rows, limits, slower }, prepared, WATCHED, saves);
      await sleep(3000);
    }
  }
}

const EXPERIMENTS: Readonly<Record<string, () => Promise<void>>> = {
  cost,
  places: () => places(),
  "places-far-from-the-database": () => places(1),
  worker: () => worker(),
  "worker-of-four": () => worker({ more: 2 }),
  "worker-far-from-its-database": () => worker({}, 1),
  everyone,
};

const [name = ""] = process.argv.slice(2);
const experiment = EXPERIMENTS[name];
if (experiment === undefined) {
  throw new Error(`there are ${Object.keys(EXPERIMENTS).join(", ")}`);
}
await experiment();
say(`${name} ended`);
