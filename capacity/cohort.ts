/**
 * How many attempts the cohort scores of one examination can be computed for:
 * `node cohort.ts <candidates>...`.
 */
import { join } from "node:path";

import {
  type Attempt,
  FILES,
  load,
  print,
  query,
  readLines,
  say,
  sleep,
  statements,
  uuidOf,
  writeLines,
} from "./lib.ts";
import {
  arrive,
  kernels,
  prepared,
  publish,
  staff,
  step,
  until,
} from "./whole.ts";

const OUTCOME = "STANDARDISED";

/** Where the computation stands, as the API gives it. */
interface Scored {
  readonly cohort_scoring?: {
    readonly last_computation?: unknown;
  };
}

await prepared();
for (const count of process.argv.slice(2).map(Number)) {
  const { id, candidates } = await publish(
    count,
    { items: 100, cohortOutcome: OUTCOME },
    {
      cohort_scores: [
        {
          method: "standardised",
          source: "SCORE",
          mean: 500,
          standard_deviation: 100,
          target: OUTCOME,
        },
      ],
    },
  );
  const started = await arrive(candidates, Math.ceil(count / 250), {
    steps: ["enter", "follow", "start", "item"],
  });
  const attempts = readLines<Attempt>(started);
  // Half of them answer the first question right: a cohort whose scores are
  // all alike has none to standardise.
  const right = writeLines(
    join(FILES, "right.jsonl"),
    attempts.filter((_, index) => index % 2 === 0),
  );
  const input = { kernel: await kernels(), connections: 32 };
  await load({ ...input, mode: "saves", input: right, rounds: 1 });
  await step(`end ${String(count)}, and follow`, async () => {
    await load({
      ...input,
      mode: "requests",
      input: writeLines(
        join(FILES, "ends.jsonl"),
        attempts.map(({ id: attempt, token }) => ({
          method: "POST",
          path: `/v1/attempts/${attempt}/end`,
          bearer: token,
        })),
      ),
    });
    return until(
      `SELECT count(*) FROM entry_attempts JOIN entries USING (organization_id, entry_id)
       WHERE examination_id = '${uuidOf(id)}' AND completed_at IS NOT NULL`,
      String(count),
      3600,
    );
  });
  const examination = `/v1/examinations/${id}`;
  await step(`close ${String(count)}`, () =>
    staff("POST", `${examination}/close`),
  );
  const found = await step(
    `score the cohort of ${String(count)}`,
    async () => {
      const began = performance.now();
      const standings: string[] = [];
      for (;;) {
        const { cohort_scoring: scoring } = await staff<Scored>(
          "GET",
          examination,
        );
        const seconds = Math.round((performance.now() - began) / 1000);
        const standing = JSON.stringify(scoring);
        if (standings.at(-1)?.endsWith(standing) !== true) {
          standings.push(`${String(seconds)} s: ${standing}`);
        }
        if (scoring?.last_computation !== undefined || seconds > 900) {
          return standings;
        }
        await sleep(1000);
      }
    },
    (standings) => standings,
  );
  print("cohort", {
    count,
    found,
    queued: await query(
      "SELECT kind, claimed_until, due_at, failures FROM queued_work ORDER BY kind",
      "platform-postgres",
    ).catch((error: unknown) => String(error)),
  });
  for (const row of await statements(8)) {
    print(`statement after the cohort of ${String(count)}`, row);
  }
}
say("ended");
