/**
 * What an examination does to the kernel at its two ends: its candidates
 * start at once, and their attempts end at once, at the delivery's end or as
 * their time limits elapse, while another delivery goes on saving.
 */
import { BUDGETS } from "../k6/budgets.ts";
import type { Check, Measurement } from "../lib/check.ts";
import { query } from "../lib/environment.ts";
import { counted, type Drive, drive } from "../lib/k6.ts";
import {
  type Delivery,
  INSTANCES,
  prepareDelivery,
  send,
  SMALL_TEST_ITEMS,
  TEST_ITEMS,
} from "../lib/kernel.ts";

/**
 * Starts attempts of `delivery` for `seconds`, whose candidates then do
 * nothing, and returns how many it was to start.
 */
async function leaveOpen(delivery: Delivery, seconds: number): Promise<number> {
  await drive("start", delivery, seconds, INSTANCES);
  return BUDGETS.start.rate * INSTANCES.length * seconds;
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
            extract(epoch FROM max(results.created_at))
     FROM attempts LEFT JOIN results USING (tenant_id, attempt_id)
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
    const delivery = await prepareDelivery({ items: TEST_ITEMS });
    const starts = await drive("start", delivery, short ? 5 : 60, INSTANCES);
    return [{ of: "`kernel/performance#Examination begins`", ...starts }];
  },
};

export const examinationEnds: Check = {
  environment: "kernel",
  async measure(short) {
    /** How long the saves go on before the end, and after it. */
    const seconds = short ? 5 : 60;
    const delivery = await prepareDelivery({ items: SMALL_TEST_ITEMS });
    const saving = await prepareDelivery({ items: TEST_ITEMS });
    // 1,500 on each instance, at 75 a second.
    const started = await leaveOpen(delivery, short ? 2 : 20);
    let endsAt = 0;
    let moved: Promise<unknown> | undefined;
    const saves = await drive("save", saving, 2 * seconds, INSTANCES, () => {
      endsAt = Date.now() / 1000 + seconds;
      moved = send(
        delivery.credential,
        "PATCH",
        `/v1/deliveries/${delivery.delivery}`,
        { ends_at: new Date(endsAt * 1000).toISOString() },
      );
    });
    await moved;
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
    const delivery = await prepareDelivery({
      items: SMALL_TEST_ITEMS,
      maxTimeSeconds,
    });
    const saving = await prepareDelivery({ items: TEST_ITEMS });
    const started = await leaveOpen(delivery, starting);
    const [[first] = []] = await query(
      "SELECT extract(epoch FROM min(created_at)) FROM attempts WHERE candidate LIKE 'start-%'",
    );
    const elapses = Number(first) + maxTimeSeconds;
    // Saves from before the first limit elapses, which leaves the length of
    // the starts to set up their attempts, until the bound after it.
    const saves = await drive(
      "save",
      saving,
      Math.ceil(elapses - Date.now() / 1000) + (short ? 10 : 180),
      INSTANCES,
    );
    const of =
      "`kernel/performance#Time limits of a simultaneous start elapse`";
    return [await ended(of, started, elapses, 180, saves)];
  },
};
