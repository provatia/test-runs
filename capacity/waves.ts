/**
 * What comes in waves: everybody starts once the start code is announced,
 * a city comes back after a power cut, and everybody ends at once, while the
 * assessment platform follows: `node waves.ts <experiment>`.
 */
import { join } from "node:path";

import {
  type Attempt,
  delay,
  FILES,
  limit,
  load,
  type Loaded,
  measured,
  print,
  query,
  readLines,
  rounded,
  say,
  statements,
  uuidOf,
  waits,
  writeLines,
} from "./lib.ts";
import {
  kernels,
  type Opened,
  platforms,
  prepared,
  publish,
  SERVICES,
  staff,
  until,
  WATCHED,
} from "./whole.ts";

/** The CPU each request of a wave cost, by service. */
function costs(used: Readonly<Record<string, unknown>>, count: number) {
  return Object.fromEntries(
    WATCHED.map((service) => [
      service,
      rounded(
        ((used[service] as { cpu_seconds: number }).cpu_seconds * 1000) / count,
        2,
      ),
    ]),
  );
}

/** A wave of the candidates of `input`, each of whom takes `steps`. */
async function wave(
  name: Readonly<Record<string, unknown>>,
  input: string,
  within: number,
  steps: readonly string[],
  startCode?: string,
): Promise<string> {
  const count = readLines(input).length;
  const output = `${input}.after`;
  for (const service of ["postgres", "platform-postgres"] as const) {
    await query("SELECT pg_stat_statements_reset()", service);
  }
  const { result, seconds, used } = await measured(WATCHED, async () => {
    const [loaded, kernel, platform] = await Promise.all([
      load({
        mode: "journeys",
        kernel: await kernels(),
        platform: await platforms(),
        input,
        output,
        journey: {
          steps,
          within_seconds: within,
          give_up_seconds: 600,
          start_code: startCode,
        },
      }),
      waits(Math.max(5, within)),
      waits(Math.max(5, within), "platform-postgres"),
    ]);
    return { loaded, kernel, platform };
  });
  print("wave", {
    ...name,
    count,
    within,
    steps,
    seconds,
    answers: (result.loaded as Loaded).answers,
    cpu_ms_each: costs(used, count),
    kernel_database_waits: result.kernel,
    platform_database_waits: result.platform,
    used,
  });
  for (const service of ["postgres", "platform-postgres"] as const) {
    for (const row of await statements(12, service)) {
      print(`statement of ${JSON.stringify(name)} in ${service}`, row);
    }
  }
  return output;
}

/** An examination with a start code, whose candidates have entered. */
async function entered(count: number): Promise<Opened & { code: string }> {
  const opened = await publish(
    count,
    { items: 100 },
    { start_code_minutes: 120, candidates_read: "score" },
  );
  const { code } = await staff<{ code: string }>(
    "POST",
    `/v1/examinations/${opened.id}/start-code`,
  );
  const candidates = await wave(
    { of: "enter" },
    opened.candidates,
    Math.ceil(count / 400),
    ["enter", "follow"],
  );
  return { ...opened, candidates, code };
}

/** The code is announced to rooms large and small, near and far. */
async function starts(slower: number): Promise<void> {
  await prepared();
  for (const [count, within] of [
    [2000, 20],
    [6000, 20],
    [6000, 1],
  ] as const) {
    const { candidates, code } = await entered(count);
    if (slower > 0) {
      await delay("postgres", slower);
      await delay("platform-postgres", slower);
    }
    const started = await wave(
      { of: "start", slower },
      candidates,
      within,
      ["start", "item", "state"],
      code,
    );
    // The power fails, and each candidate enters again within the time.
    await wave({ of: "reconnect", slower }, started, within, [
      "enter",
      "follow",
      "take",
      "item",
      "state",
    ]);
  }
}

/** The same on the limits of the reference environment. */
async function limited(): Promise<void> {
  await prepared();
  const reference = async () => {
    await limit("kernel-1", { cpus: 0.5, cpuset: "0" });
    await limit("kernel-2", { cpus: 0.5, cpuset: "0" });
    await limit("postgres", { cpus: 1.5, cpuset: "1-2" });
    await limit("platform", { cpus: 0.5, cpuset: "3" });
    await limit("platform-2", { cpus: 0.5, cpuset: "1-2" });
    await limit("platform-postgres", { cpus: 0.5, cpuset: "3" });
  };
  const free = async () => {
    for (const service of WATCHED) {
      await limit(service, { cpus: 4, cpuset: "0-3" });
    }
  };
  for (const [count, within] of [
    [1500, 60],
    [3000, 60],
    [6000, 60],
    [12_000, 60],
  ] as const) {
    await free();
    const { candidates, code } = await entered(count);
    await reference();
    const started = await wave(
      { of: "start", limited: true },
      candidates,
      within,
      ["start", "item", "state"],
      code,
    );
    await wave({ of: "reconnect", limited: true }, started, within, [
      "enter",
      "follow",
      "take",
      "item",
      "state",
    ]);
  }
}

/** Many attempts end at once, and `instances` of the platform follow. */
async function following(): Promise<void> {
  await prepared();
  for (const instances of [2, 1, 2]) {
    const count = 4000;
    const { id, candidates, code } = await entered(count);
    const started = await wave(
      { of: "start" },
      candidates,
      15,
      ["start", "item"],
      code,
    );
    const { docker } = await import("../performance/lib/environment.ts");
    const { containers } = await import("./lib.ts");
    const [second = ""] = await containers("platform-2");
    if (instances === 1) {
      await docker(["pause", second]);
    }
    for (const service of ["postgres", "platform-postgres"] as const) {
      await query("SELECT pg_stat_statements_reset()", service);
    }
    const watched = SERVICES.concat("postgres", "platform-postgres");
    const { result, seconds, used } = await measured(watched, async () => {
      const ended = await load({
        mode: "requests",
        kernel: await kernels(),
        connections: 64,
        input: writeLines(
          join(FILES, "ends.jsonl"),
          readLines<Attempt>(started).map((attempt) => ({
            method: "POST",
            path: `/v1/attempts/${attempt.id}/end`,
            bearer: attempt.token,
          })),
        ),
      });
      const began = performance.now();
      const all = await until(
        `SELECT count(*) FROM entry_attempts JOIN entries USING (organization_id, entry_id)
         WHERE examination_id = '${uuidOf(id)}' AND completed_at IS NOT NULL`,
        String(count),
        900,
        500,
      );
      return {
        answers: ended.answers,
        all,
        followed_after_s: rounded((performance.now() - began) / 1000, 1),
      };
    });
    print("following", {
      instances,
      count,
      seconds,
      ...result,
      cpu_ms_each: costs(used, count),
      used,
    });
    for (const service of ["postgres", "platform-postgres"] as const) {
      for (const row of await statements(14, service)) {
        print(`statement of ${String(instances)} following, ${service}`, row);
      }
    }
    if (instances === 1) {
      await docker(["unpause", second]);
    }
  }
}

const EXPERIMENTS: Readonly<Record<string, () => Promise<void>>> = {
  waves: () => starts(0),
  "waves-far-from-the-databases": () => starts(1),
  "waves-limited": limited,
  following,
};

const [name = ""] = process.argv.slice(2);
const experiment = EXPERIMENTS[name];
if (experiment === undefined) {
  throw new Error(`there are ${Object.keys(EXPERIMENTS).join(", ")}`);
}
await experiment();
say(`${name} ended`);
