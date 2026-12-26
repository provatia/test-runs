/**
 * What the screens of invigilators cost as an examination grows, whatever the
 * room each shows: `node observe.ts <candidates>...`.
 */
import { join } from "node:path";

import { testStaffSession } from "../tools/platform-testing/src/staff-session.ts";
import {
  type Attempt,
  FILES,
  load,
  measured,
  print,
  query,
  readLines,
  rounded,
  say,
  sleep,
  statements,
  writeLines,
} from "./lib.ts";
import {
  arrive,
  kernels,
  prepared,
  publish,
  SERVICES,
  staff,
  step,
  WATCHED,
} from "./whole.ts";

/** As `packages/staff-interface` waits after each reading. */
const PAUSE_MILLISECONDS = 2000;

const ORIGINS = ["http://127.0.0.1:8183", "http://127.0.0.1:8184"];

interface Look {
  readonly ms: number;
  readonly status: number;
  readonly bytes: number;
}

/** One screen, which shows `room` on the instance at `origin` for `seconds`. */
async function screen(
  examination: string,
  room: string,
  origin: string,
  seconds: number,
): Promise<Look[]> {
  const until = performance.now() + seconds * 1000;
  const looks: Look[] = [];
  const asked = new URLSearchParams({ room }).toString();
  while (performance.now() < until) {
    const began = performance.now();
    const answer = await fetch(
      `${origin}/v1/examinations/${examination}/observation/counts?${asked}`,
      { headers: { cookie: testStaffSession(), origin: ORIGINS[0] ?? "" } },
    );
    const text = await answer.text();
    looks.push({
      ms: Math.round(performance.now() - began),
      status: answer.status,
      bytes: text.length,
    });
    await sleep(PAUSE_MILLISECONDS);
  }
  return looks;
}

function summary(looks: readonly Look[]) {
  const times = looks.map(({ ms }) => ms).sort((one, other) => one - other);
  return {
    looks: looks.length,
    statuses: [...new Set(looks.map(({ status }) => status))],
    median_ms: times[Math.floor(times.length / 2)],
    most_ms: times.at(-1),
  };
}

const counts = process.argv.slice(2).map(Number);
const most = Math.max(...counts);
await prepared();
const IN_ROOM = 25;
// With a time limit, as every examination has one: what is left of it is part
// of what a screen shows.
const { id, candidates } = await publish(
  most,
  { items: 100, maxTimeSeconds: 4 * 3600 },
  {},
  IN_ROOM,
);
const everyone = readLines(candidates);
const writing: Attempt[] = [];
for (const count of counts) {
  const coming = everyone.slice(writing.length, count);
  const part = writeLines(join(FILES, `part-${String(count)}.jsonl`), coming);
  const started = await arrive(part, Math.ceil(coming.length / 200), {
    steps: ["enter", "follow", "start", "item"],
  });
  writing.push(...readLines<Attempt>(started));
  const attempts = writeLines(join(FILES, "writing.jsonl"), writing);
  // None, one, those of a school, and one for each room.
  for (const screens of new Set([0, 1, 40, Math.ceil(count / IN_ROOM)])) {
    const seconds = 60;
    for (const service of ["postgres", "platform-postgres"] as const) {
      await query("SELECT pg_stat_statements_reset()", service);
    }
    const { result, used } = await measured(WATCHED, async () => {
      const [saved, ...looks] = await Promise.all([
        load({
          mode: "saves",
          kernel: await kernels(),
          input: attempts,
          output: attempts,
          rate: 200,
          seconds,
        }),
        ...Array.from({ length: screens }, (_, index) =>
          screen(
            id,
            `Room ${String(index % Math.ceil(count / IN_ROOM))}`,
            ORIGINS[index % ORIGINS.length] ?? "",
            seconds,
          ),
        ),
      ]);
      return { saved, looks };
    });
    writing.splice(0, writing.length, ...readLines<Attempt>(attempts));
    print("observed", {
      open: writing.length,
      screens,
      ...summary(result.looks.flat()),
      platform_ms_each_look: rounded(
        (["platform", "platform-2"]
          .map((service) => (used[service] as { cpus: number }).cpus)
          .reduce((sum, cpus) => sum + cpus, 0) *
          seconds *
          1000) /
          Math.max(1, result.looks.flat().length),
        2,
      ),
      saves: result.saved.answers,
      cpus: Object.fromEntries(
        [...SERVICES, "postgres", "platform-postgres"].map((service) => [
          service,
          rounded((used[service] as { cpus: number }).cpus, 2),
        ]),
      ),
      used,
    });
    for (const service of ["postgres", "platform-postgres"] as const) {
      for (const row of await statements(5, service)) {
        print(
          `statement with ${String(writing.length)} open and ${String(screens)} screens, ${service}`,
          row,
        );
      }
    }
  }
  // Everybody is paused and goes on, as when a question is found to be wrong.
  for (const act of ["suspension", "resumption"]) {
    await step(
      `${act} of ${String(count)}`,
      () =>
        staff<{ changed: number; not_changed: unknown[] }>(
          "POST",
          `/v1/examinations/${id}/${act}`,
        ).then(
          ({ changed, not_changed: left }) => ({ changed, left: left.length }),
          (error: unknown) => ({ failed: String(error).slice(0, 300) }),
        ),
      (found) => found,
    );
  }
}
say("ended");
