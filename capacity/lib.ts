/**
 * What the runs that look for a limit share: the environment of the suite
 * with other limits, the load, and what the containers and the database did
 * meanwhile.
 */
import { execFile, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { text } from "node:stream/consumers";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

import { COMPOSE, docker, query } from "../performance/lib/environment.ts";

export { query, sleep };

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** The directory of the inputs and outputs of the load. */
export const FILES = mkdtempSync(join(tmpdir(), "capacity-"));

/** Prints `name` and what was found, as one line that a script can read. */
export function print(name: string, found: unknown): void {
  console.log(`RESULT ${name} ${JSON.stringify(found)}`);
}

/** The time since the script began, which the progress lines carry. */
export function say(what: string): void {
  console.log(`[${performance.now().toFixed(0).padStart(8)} ms] ${what}`);
}

/** Compose on the suite's environment as `files` change it. */
function composeWith(files: readonly string[]): string[] {
  return [...COMPOSE, ...files.flatMap((file) => ["--file", here(file)])];
}

/** How the environment differs from the suite's. */
export interface Changes {
  /** The variables of `compose.yaml`. */
  readonly variables?: Readonly<Record<string, string>>;
  /** The files besides it. */
  readonly files?: readonly string[];
  /** The further instances of the kernel. */
  readonly more?: number;
}

/** Starts `services` as `changes` say, once what ran before is removed. */
export async function up(
  services: readonly string[],
  { variables = {}, files = [], more = 0 }: Changes = {},
): Promise<void> {
  Object.assign(process.env, variables);
  running.clear();
  const compose = composeWith(["compose.yaml", ...files]);
  await docker(
    [...compose, "down", "--volumes", "--remove-orphans", "--timeout", "5"],
    { timeout: 300_000 },
  );
  await docker(
    [
      ...[...compose, "up", "--detach", "--no-build"],
      ...(more === 0 ? [] : ["--scale", `kernel-more=${String(more)}`]),
      ...services,
      ...(more === 0 ? [] : ["kernel-more"]),
    ],
    { timeout: 300_000 },
  );
  for (const service of [...services, ...(more === 0 ? [] : ["kernel-more"])]) {
    if (/postgres|nginx/.test(service)) {
      continue;
    }
    for (const address of await addresses(service)) {
      await ready(address);
    }
  }
}

async function ready(address: string): Promise<void> {
  const until = Date.now() + 120_000;
  for (;;) {
    const answered = await fetch(`http://${address}/health/ready`).then(
      ({ ok }) => ok,
      () => false,
    );
    if (answered) {
      return;
    }
    if (Date.now() > until) {
      throw new Error(`${address} was not ready in time`);
    }
    await sleep(200);
  }
}

/** The containers of each service, since the environment was started. */
const running = new Map<string, string[]>();

/** The containers of `service`. */
export async function containers(service: string): Promise<string[]> {
  const known = running.get(service);
  if (known !== undefined) {
    return known;
  }
  const compose = composeWith(["compose.yaml"]);
  const listed = await docker([...compose, "ps", "--quiet", service]);
  const found = listed.split("\n").filter((id) => id !== "");
  running.set(service, found);
  return found;
}

/** The address of each instance of `service` on the network of the containers. */
export async function addresses(service: string): Promise<string[]> {
  const port = service.startsWith("platform") ? 8082 : 8080;
  const found: string[] = [];
  for (const id of await containers(service)) {
    const address = await docker([
      ...["inspect", "--format"],
      "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}",
      id,
    ]);
    found.push(`${address}:${String(port)}`);
  }
  return found;
}

/** Gives each container of `service` other limits while it runs. */
export async function limit(
  service: string,
  {
    cpus,
    cpuset,
    mebibytes,
  }: {
    readonly cpus?: number;
    readonly cpuset?: string;
    readonly mebibytes?: number;
  },
): Promise<void> {
  for (const id of await containers(service)) {
    await docker([
      "update",
      ...(cpus === undefined ? [] : ["--cpus", String(cpus)]),
      ...(cpuset === undefined ? [] : ["--cpuset-cpus", cpuset]),
      ...(mebibytes === undefined
        ? []
        : [
            ...["--memory", `${String(mebibytes)}m`],
            ...["--memory-swap", `${String(mebibytes)}m`],
          ]),
      id,
    ]);
  }
}

/**
 * Puts `milliseconds` on each round trip to `service`, as between two
 * computers.
 */
export async function delay(
  service: string,
  milliseconds: number,
): Promise<void> {
  for (const id of await containers(service)) {
    const process = await docker(["inspect", "--format", "{{.State.Pid}}", id]);
    await promisify(execFile)("sudo", [
      ...["nsenter", "--net", "--target", process],
      ...["tc", "qdisc", "replace", "dev", "eth0", "root", "netem"],
      ...["delay", `${String(milliseconds)}ms`, "limit", "100000"],
    ]);
  }
}

/** What a container used up to a moment. */
interface Used {
  readonly cpu: number;
  readonly throttled: number;
  readonly memory: number;
}

const groups = new Map<string, string>();

/** The control group of the container `id`, whose files count what it uses. */
async function groupOf(id: string): Promise<string> {
  const known = groups.get(id);
  if (known !== undefined) {
    return known;
  }
  const process = await docker(["inspect", "--format", "{{.State.Pid}}", id]);
  const [, group = ""] =
    /^0::(.*)$/m.exec(readFileSync(`/proc/${process}/cgroup`, "utf8")) ?? [];
  groups.set(id, `/sys/fs/cgroup${group}`);
  return `/sys/fs/cgroup${group}`;
}

async function used(service: string): Promise<Used> {
  const total = { cpu: 0, throttled: 0, memory: 0 };
  for (const id of await containers(service)) {
    const group = await groupOf(id);
    const cpu = readFileSync(`${group}/cpu.stat`, "utf8");
    const field = (name: string) =>
      Number(new RegExp(`^${name} (\\d+)$`, "m").exec(cpu)?.[1] ?? 0) / 1e6;
    total.cpu += field("usage_usec");
    total.throttled += field("throttled_usec");
    total.memory +=
      Number(readFileSync(`${group}/memory.current`, "utf8")) / 2 ** 20;
  }
  return total;
}

/** The process of the only container of `service`, as the machine numbers it. */
async function processOf(service: string): Promise<string> {
  const [id = ""] = await containers(service);
  return docker(["inspect", "--format", "{{.State.Pid}}", id]);
}

/** The most memory that each service has held since a moment, in MiB. */
export const peak = {
  async reset(services: readonly string[]): Promise<void> {
    for (const service of services) {
      const process = await processOf(service);
      const reset = `echo 5 > /proc/${process}/clear_refs`;
      await promisify(execFile)("sudo", ["sh", "-c", reset]);
    }
  },
  async read(services: readonly string[]): Promise<Record<string, number>> {
    const found: Record<string, number> = {};
    for (const service of services) {
      const process = await processOf(service);
      const status = readFileSync(`/proc/${process}/status`, "utf8");
      const [, kibibytes] = /^VmHWM:\s+(\d+) kB$/m.exec(status) ?? [];
      found[service] = Math.round(Number(kibibytes) / 1024);
    }
    return found;
  },
};

/** The jiffies of the machine: all, idle, and stolen by its host. */
function machine(): { all: number; idle: number; stolen: number } {
  const [line = ""] = readFileSync("/proc/stat", "utf8").split("\n");
  const fields = line.split(/\s+/).slice(1).map(Number);
  return {
    all: fields.slice(0, 8).reduce((sum, field) => sum + field, 0),
    idle: (fields[3] ?? 0) + (fields[4] ?? 0),
    stolen: fields[7] ?? 0,
  };
}

/** The counters of the database, summed since it started. */
const COUNTERS = `SELECT json_build_object(
  'commits', (SELECT sum(xact_commit) FROM pg_stat_database),
  'blocks_read', (SELECT sum(blks_read) FROM pg_stat_database),
  'blocks_hit', (SELECT sum(blks_hit) FROM pg_stat_database),
  'wal_bytes', (SELECT wal_bytes FROM pg_stat_wal),
  'wal_records', (SELECT wal_records FROM pg_stat_wal),
  'wal_images', (SELECT wal_fpi FROM pg_stat_wal),
  'wal_syncs', (SELECT coalesce((to_jsonb(wal) ->> 'wal_sync')::bigint, 0) FROM pg_stat_wal AS wal),
  'wal_buffers_full', (SELECT wal_buffers_full FROM pg_stat_wal),
  'checkpoints', (SELECT num_timed + num_requested FROM pg_stat_checkpointer),
  'attempts_updated', (SELECT n_tup_upd FROM pg_stat_user_tables WHERE relname = 'attempts'),
  'attempts_updated_hot', (SELECT n_tup_hot_upd FROM pg_stat_user_tables WHERE relname = 'attempts'),
  'sessions_updated', (SELECT n_tup_upd FROM pg_stat_user_tables WHERE relname = 'item_sessions'),
  'sessions_updated_hot', (SELECT n_tup_hot_upd FROM pg_stat_user_tables WHERE relname = 'item_sessions'),
  'autovacuums', (SELECT sum(autovacuum_count) FROM pg_stat_user_tables))`;

async function counters(
  service: "postgres" | "platform-postgres",
): Promise<Record<string, number>> {
  const [[row = "{}"] = []] = await query(COUNTERS, service);
  return JSON.parse(row) as Record<string, number>;
}

/** What `services` and their databases used while `work` went on. */
export async function measured<T>(
  services: readonly string[],
  work: () => Promise<T>,
): Promise<{ result: T; seconds: number; used: Record<string, unknown> }> {
  const databases = services.filter((service) =>
    service.endsWith("postgres"),
  ) as ("postgres" | "platform-postgres")[];
  const read = async () => ({
    at: performance.now(),
    machine: machine(),
    services: await Promise.all(services.map(used)),
    databases: await Promise.all(databases.map(counters)),
  });
  const from = await read();
  const result = await work();
  const to = await read();
  const seconds = (to.at - from.at) / 1000;
  const found: Record<string, unknown> = {};
  services.forEach((service, index) => {
    const [before, after] = [from.services[index], to.services[index]];
    if (before !== undefined && after !== undefined) {
      found[service] = {
        cpus: rounded((after.cpu - before.cpu) / seconds, 3),
        cpu_seconds: rounded(after.cpu - before.cpu, 2),
        throttled: rounded((after.throttled - before.throttled) / seconds, 2),
        mebibytes: Math.round(after.memory),
      };
    }
  });
  databases.forEach((service, index) => {
    const [before = {}, after = {}] = [
      from.databases[index],
      to.databases[index],
    ];
    found[`${service} counters`] = Object.fromEntries(
      Object.entries(after).map(([name, value]) => [
        name,
        value - (before[name] ?? 0),
      ]),
    );
  });
  const all = to.machine.all - from.machine.all;
  found["machine"] = {
    idle: rounded((to.machine.idle - from.machine.idle) / all, 3),
    stolen: rounded((to.machine.stolen - from.machine.stolen) / all, 4),
  };
  return { result, seconds: rounded(seconds, 2), used: found };
}

/** The UUID that the database holds for the identifier `id` of an API. */
export function uuidOf(id: string): string {
  const [, written = ""] = id.split("_");
  let number = 0n;
  for (const character of written) {
    const digit = "0123456789abcdefghjkmnpqrstvwxyz".indexOf(character);
    number = number * 32n + BigInt(digit);
  }
  const hex = number.toString(16).padStart(32, "0");
  return hex.replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, "$1-$2-$3-$4-$5");
}

export function rounded(value: number, digits: number): number {
  return Number(value.toFixed(digits));
}

/** How the requests of one kind were answered. */
export interface Answers {
  readonly statuses: Readonly<Record<string, number>>;
  readonly a_second: number;
  readonly median_ms?: number;
  readonly p99_ms?: number;
  readonly most_ms?: number;
  readonly last_success_s: number;
}

/** What the program of `load/` prints. */
export interface Loaded {
  readonly seconds: number;
  readonly left_out: number;
  readonly own_cpu_seconds: number;
  readonly answers: Readonly<Record<string, Answers>>;
}

/** Runs the load that `options` say, on `cpuset`. */
export async function load(
  options: Readonly<Record<string, unknown>>,
  cpuset = "0-3",
): Promise<Loaded> {
  const running = spawn(
    "taskset",
    ["--cpu-list", cpuset, here("load/target/release/load")],
    { stdio: ["pipe", "pipe", "inherit"] },
  );
  running.stdin.end(JSON.stringify(options));
  return JSON.parse(await text(running.stdout)) as Loaded;
}

/** An attempt, as the load takes it. */
export interface Attempt {
  readonly id: string;
  readonly token: string;
  readonly item: string;
  readonly revision: number;
}

export function readLines<T>(path: string): T[] {
  return readFileSync(path, "utf8")
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line) as T);
}

export function writeLines(path: string, lines: readonly unknown[]): string {
  writeFileSync(path, lines.map((line) => JSON.stringify(line)).join("\n"));
  return path;
}

/**
 * Starts `count` attempts of the delivery `of`, each at its first item, and
 * returns the file that holds them.
 */
export async function startAttempts(
  of: { readonly credential: string; readonly delivery: string },
  count: number,
  kernel: readonly string[],
  name = "attempts",
): Promise<string> {
  const started = join(FILES, `${name}-started.jsonl`);
  const starts = await load({
    mode: "requests",
    kernel,
    connections: 40,
    input: writeLines(
      join(FILES, `${name}-starts.jsonl`),
      Array.from({ length: count }, (_, index) => ({
        method: "POST",
        path: `/v1/deliveries/${of.delivery}/attempts`,
        bearer: of.credential,
        body: { candidate: `${name}-${String(index)}` },
      })),
    ),
    output: started,
    keep: { id: "/attempt/id", token: "/candidate_session_token/token" },
  });
  say(`started ${String(count)}: ${JSON.stringify(starts.answers)}`);
  const lines = readLines<{ id: string; token: string }>(started);
  const viewed = join(FILES, `${name}-viewed.jsonl`);
  await load({
    mode: "requests",
    kernel,
    connections: 40,
    input: writeLines(
      join(FILES, `${name}-views.jsonl`),
      lines.map(({ id, token }) => ({
        method: "GET",
        path: `/v1/attempts/${id}/item`,
        bearer: token,
      })),
    ),
    output: viewed,
    keep: { item: "/item", revision: "/revision" },
  });
  return writeLines(
    join(FILES, `${name}.jsonl`),
    readLines<{ number: number; item: string; revision: number }>(viewed).map(
      ({ number, item, revision }) => ({
        id: lines[number]?.id,
        token: lines[number]?.token,
        item,
        revision,
      }),
    ),
  );
}

/**
 * What the connections of the database wait for, asked every 100 ms for
 * `seconds`: the share of the looks at each, the most often first.
 */
export async function waits(
  seconds: number,
  service: "postgres" | "platform-postgres" = "postgres",
): Promise<Record<string, number>> {
  const looks = seconds * 10;
  const asked = spawn(
    "docker",
    [
      ...COMPOSE,
      ...["exec", "-T", service, "psql", "--username=provatia"],
      ...["--no-align", "--tuples-only", "--quiet"],
    ],
    { stdio: ["pipe", "pipe", "inherit"] },
  );
  asked.stdin.end(
    `SELECT state || ' ' || coalesce(wait_event_type || ':' || wait_event, 'CPU'), count(*)
     FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()
     GROUP BY 1 \\watch interval=0.1 count=${String(looks)}\n`,
  );
  const found = new Map<string, number>();
  for (const line of (await text(asked.stdout)).split("\n")) {
    const [name = "", count] = line.split("|");
    if (count !== undefined) {
      found.set(name, (found.get(name) ?? 0) + Number(count));
    }
  }
  return Object.fromEntries(
    [...found]
      .sort(([, one], [, other]) => other - one)
      .map(([name, count]) => [name, rounded(count / looks, 2)]),
  );
}

/** The statements that took the database most time since the last reset. */
export async function statements(
  most = 25,
  service: "postgres" | "platform-postgres" = "postgres",
): Promise<string[][]> {
  return query(
    `SELECT calls, plans, round(total_exec_time::numeric, 1), round(mean_exec_time::numeric, 4),
            round(total_plan_time::numeric, 1), rows, shared_blks_hit, shared_blks_read, wal_bytes,
            left(regexp_replace(query, '\\s+', ' ', 'g'), 150)
     FROM pg_stat_statements ORDER BY total_exec_time DESC LIMIT ${String(most)}`,
    service,
  );
}

/**
 * Where the CPUs of the machine go while `work` goes on, for `seconds`: the
 * share of each process, of each program within it, and of each function.
 */
export async function profiled<T>(
  name: string,
  seconds: number,
  work: () => Promise<T>,
): Promise<T> {
  const samples = join(FILES, `${name}.perf`);
  const run = promisify(execFile);
  const recorded = run("sudo", [
    ...["perf", "record", "--all-cpus", "--event", "cpu-clock"],
    ...["--freq", "499", "--output", samples, "--"],
    ...["sleep", String(seconds)],
  ]);
  const result = await work();
  await recorded;
  for (const [sort, least] of [
    ["comm", "0.5"],
    ["comm,dso", "0.5"],
    ["comm,dso,symbol", "0.25"],
  ] as const) {
    const { stdout } = await run(
      "sudo",
      [
        ...["perf", "report", "--input", samples, "--stdio", "--sort", sort],
        ...["--percent-limit", least],
      ],
      { maxBuffer: 2 ** 26 },
    );
    for (const line of stdout.split("\n")) {
      if (line !== "" && !line.startsWith("#")) {
        print(`profile ${name} by ${sort}`, line.trim().replace(/\s+/g, " "));
      }
    }
  }
  return result;
}
