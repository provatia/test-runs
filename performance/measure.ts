/**
 * Measures the budgets of the specs, each check on a reference environment
 * of its own, and records them in `baseline.md`; README.md says how to run
 * it. Exits with status 1 when a budget is missed or a check fails.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { parseArgs } from "node:util";

import { admission, entry, finish, platformWaits } from "./checks/arrival.ts";
import { cohortScores } from "./checks/cohort-scores.ts";
import { operations } from "./checks/operations.ts";
import { packageImports } from "./checks/package-imports.ts";
import { player } from "./checks/player.ts";
import { reading } from "./checks/reading.ts";
import {
  examinationEnds,
  simultaneousStart,
  timeLimitsElapse,
} from "./checks/simultaneous.ts";
import { promptAnswers, waitingRequests } from "./checks/waits.ts";
import { recorded } from "./lib/baseline.ts";
import type { Check, Measurement } from "./lib/check.ts";
import { build, measureLimits, remove, start } from "./lib/environment.ts";
import { untilIdle } from "./lib/idle.ts";

const BASELINE = new URL("baseline.md", import.meta.url);

/** How long the computer may take to come to rest after a check. */
const MAX_REST_SECONDS = 300;

const CHECKS: Readonly<Record<string, Check>> = {
  operations,
  "simultaneous-start": simultaneousStart,
  "examination-ends": examinationEnds,
  "time-limits-elapse": timeLimitsElapse,
  "prompt-answers": promptAnswers,
  "waiting-requests": waitingRequests,
  "package-imports": packageImports,
  entry,
  admission,
  finish,
  "platform-waits": platformWaits,
  reading,
  "cohort-scores": cohortScores,
  player,
};

/** The measurements of `check`, on an environment that is gone after it. */
async function measure(
  check: Check,
  short: boolean,
): Promise<readonly Measurement[]> {
  try {
    await start(check.environment);
    const limits = await measureLimits(check.environment);
    if (!limits.met && !short) {
      throw new Error(
        `the environment is not the one specified: ${limits.measured}`,
      );
    }
    return [limits, ...(await check.measure(short))];
  } finally {
    await remove();
  }
}

const { values, positionals } = parseArgs({
  options: { short: { type: "boolean", default: false } },
  allowPositionals: true,
});
const names = positionals.length === 0 ? Object.keys(CHECKS) : positionals;
const checks = names.map((name): [string, Check] => {
  const check = CHECKS[name];
  if (check === undefined) {
    throw new Error(
      `no check is named ${name}; there are ${Object.keys(CHECKS).join(", ")}`,
    );
  }
  return [name, check];
});
if (!values.short) {
  await untilIdle(0);
}
/** The model of this computer's processor, which Node.js reads on no Linux of Arm. */
function processor(): string {
  const model = cpus()[0]?.model ?? "unknown";
  if (model !== "unknown") {
    return model;
  }
  const described = execFileSync("lscpu", { encoding: "utf8" });
  return /^Model name:\s*(.+)$/m.exec(described)?.[1] ?? model;
}
const revision = execFileSync(
  "git",
  ["describe", "--always", "--dirty", "--exclude=*"],
  { encoding: "utf8" },
).trim();
const condition = `${new Date().toISOString().slice(0, 10)}, ${revision}, ${processor()}`;
await build();
for (const [name, check] of checks) {
  console.log(`\n${name}`);
  try {
    if (!values.short) {
      await untilIdle(MAX_REST_SECONDS);
    }
    const measurements = await measure(check, values.short);
    if (!values.short) {
      // Work that began meanwhile may have made the measurements its own.
      await untilIdle(MAX_REST_SECONDS);
      writeFileSync(
        BASELINE,
        recorded(readFileSync(BASELINE, "utf8"), measurements, condition),
      );
    }
    for (const { of, measured, met } of measurements) {
      console.log(`${met ? "met   " : "MISSED"} ${of}: ${measured}`);
      if (!met && !values.short) {
        process.exitCode = 1;
      }
    }
  } catch (error: unknown) {
    console.error(`FAILED ${name}:`, error);
    process.exitCode = 1;
  }
}
