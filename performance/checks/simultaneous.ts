/**
 * What an examination does to the kernel at its two ends: its candidates
 * start at once, and their attempts end at once, at the delivery's end or as
 * their time limits elapse, while another delivery goes on saving.
 */
import type { Load } from "../k6/script-input.ts";
import type { Check, Measurement } from "../lib/check.ts";
import { query } from "../lib/environment.ts";
import { counted, type Drive, drive } from "../lib/k6.ts";
import { INSTANCES, prepareLoad, SMALL_TEST_ITEMS } from "../lib/kernel.ts";

/**
 * The time in which the starts are prepared and both loads begin, at most:
 * under 1.5 s on a machine of CI.
 */
const MAX_BEGINNING_SECONDS = 5;

/** The seconds since 1970. */
const now = () => Date.now() / 1000;

/**
 * Drives `starts` for `seconds`, whose candidates then do nothing, and
 * returns how many attempts were to start.
 */
async function leaveOpen(
  starts: Omit<Load, "seconds">,
  seconds: number,
): Promise<number> {
  await drive(starts, seconds);
  return starts.rate * seconds;
}

/**
 * What became of the `started` attempts left open, which were to be
 * completed with their results within `bound` seconds of `due`, in seconds
 * since 1970, while the `saves` of another delivery went on.
 */
async function ended(
  of: string,
  started: number,
  due: number,
  bound: number,
  saves: Drive,
): Promise<Measurement> {
  // The load suite names the candidates it starts after the operation.
  const [[attempts, open, last] = []] = await query(
    `SELECT count(*),
            count(*) FILTER (WHERE attempts.state <> 'completed' OR results.result_id IS NULL),
            extract(epoch FROM max(completions.occurred_at))
     FROM attempts LEFT JOIN results USING (tenant_id, attempt_id)
          LEFT JOIN events AS completions
              ON completions.resource_id = attempts.attempt_id AND completions.type = 'attempt.completed'
     WHERE attempts.candidate LIKE 'start-%'`,
  );
  const seconds = Number(last) - due;
  return {
    of,
    measured: `${counted(Number(attempts), "attempts")} of ${counted(started, "to start")}, ${String(open)} left without a result, the last completed after ${seconds.toFixed(1)} s; saves meanwhile: ${saves.measured}`,
    met:
      Number(attempts) >= started &&
      Number(open) === 0 &&
      seconds <= bound &&
      saves.met,
  };
}

export const simultaneousStart: Check = {
  environment: "kernel",
  async measure(short) {
    const load = await prepareLoad("start", INSTANCES);
    const starts = await drive(load, short ? 5 : 60);
    return [{ of: "`kernel/performance#Examination begins`", ...starts }];
  },
};

export const examinationEnds: Check = {
  environment: "kernel",
  async measure(short) {
    // 1,500 on each instance, at 75 a second.
    const starting = short ? 2 : 20;
    /** How long the saves go on before the end, and after it. */
    const seconds = short ? 5 : 60;
    const saving = await prepareLoad("save", INSTANCES);
    const endsAt = now() + MAX_BEGINNING_SECONDS + starting + seconds;
    const starts = await prepareLoad(
      "start",
      INSTANCES,
      { items: SMALL_TEST_ITEMS },
      new Date(endsAt * 1000),
    );
    const started = await leaveOpen(starts, starting);
    const saves = await drive(saving, Math.ceil(endsAt - now()) + seconds);
    const of = "`kernel/performance#Examination ends`";
    return [await ended(of, started, endsAt, 60, saves)];
  },
};

export const timeLimitsElapse: Check = {
  environment: "kernel",
  async measure(short) {
    const starting = short ? 2 : 60;
    // Longer than the starts, so that all are open as the first elapses.
    const maxTimeSeconds = 2 * starting + (short ? 10 : 0);
    const starts = await prepareLoad("start", INSTANCES, {
      items: SMALL_TEST_ITEMS,
      maxTimeSeconds,
    });
    const saving = await prepareLoad("save", INSTANCES);
    const started = await leaveOpen(starts, starting);
    const [[first] = []] = await query(
      "SELECT extract(epoch FROM min(created_at)) FROM attempts WHERE candidate LIKE 'start-%'",
    );
    const elapses = Number(first) + maxTimeSeconds;
    // From before the first limit elapses until the bound after it.
    const saves = await drive(
      saving,
      Math.ceil(elapses - now()) + (short ? 10 : 180),
    );
    const of =
      "`kernel/performance#Time limits of a simultaneous start elapse`";
    return [await ended(of, started, elapses, 180, saves)];
  },
};
