/**
 * The candidates of an examination arrive at the assessment platform: they
 * enter their access codes, wait, and are admitted; and they finish together.
 */
import { setTimeout as sleep } from "node:timers/promises";
import type { Entry } from "@provatia/platform-testing/examinations";
import {
  asStaff,
  testStaffSession,
} from "@provatia/platform-testing/staff-session";

import { END_SECONDS, ENTRY } from "../k6/budgets.ts";
import type { Room } from "../k6/script-input.ts";
import type { Check } from "../lib/check.ts";
import { ADDRESSES, query } from "../lib/environment.ts";
import { counted, describe, met, runK6, valueOf } from "../lib/k6.ts";
import { entryTokens, publishExamination } from "../lib/platform.ts";
import { answered, holdWaiting, median, WAIT_SECONDS } from "../lib/waits.ts";

/** The path that waits for a change to a waiting entry. */
const WAITING = `/v1/entry?seen=waiting&wait=${String(WAIT_SECONDS)}`;

export const entry: Check = {
  environment: "platform",
  async measure(short) {
    const count = ENTRY.rate * (short ? 2 : 60);
    const { entries } = await publishExamination(count);
    const metrics = await runK6(
      "entry.ts",
      entries.map(({ accessCode }) => accessCode),
      count / ENTRY.rate,
    );
    const [[waiting] = []] = await query(
      "SELECT count(*) FROM entries WHERE state = 'waiting'",
      "platform-postgres",
    );
    return [
      {
        of: "`platform/performance#Candidates arrive together`",
        measured: `${describe(metrics, "entry")}; ${counted(Number(waiting), "entries")} waiting`,
        met: met(metrics) && Number(waiting) === count,
      },
    ];
  },
};

/**
 * The room of `count` candidates who wait, ready to be admitted, of an
 * examination created with the members of `settings` besides.
 */
async function waitingRoom(
  count: number,
  settings: Readonly<Record<string, unknown>> = {},
): Promise<Room> {
  const { id, entries } = await publishExamination(count, settings);
  return {
    examination: id,
    cookie: testStaffSession(),
    origin: ADDRESSES.platform,
    entryTokens: await entryTokens(entries),
  };
}

export const admission: Check = {
  environment: "platform",
  async measure(short) {
    // The slowest starts an examination can ask for: those within an
    // exposure limit are drawn one after another.
    const room = await waitingRoom(short ? 20 : 1000, {
      exposure_limit_percent: 40,
    });
    const metrics = await runK6("admission.ts", room, 120);
    const seconds = valueOf(metrics, "room_admitted", "max") / 1000;
    const started =
      valueOf(metrics, "http_req_duration{operation:start}", "max") / 1000;
    const among = `of ${counted(room.entryTokens.length, "candidates")}`;
    return [
      {
        of: "`platform/performance#A thousand candidates admitted at once`",
        measured: `${counted(valueOf(metrics, "entries_admitted", "count"), among)} were shown the start page ${seconds.toFixed(1)} s after the admission, and ${counted(valueOf(metrics, "tokens_accepted", "count"), "held")} an accepted token from a start answered in ${started.toFixed(1)} s at most; ${counted(valueOf(metrics, "http_req_failed", "passes"), "requests")} failed`,
        met: met(metrics),
      },
    ];
  },
};

/**
 * How long after the examination's end, in seconds since 1970, the instance
 * had recorded the completion of `count` attempts, once it has or the bound
 * has passed; and how many it had recorded. An attempt completed before the
 * end is of another room.
 */
async function recordedEnd(
  endsAt: number,
  count: number,
): Promise<{ seconds: number; recorded: number }> {
  for (;;) {
    const [[recorded, last] = []] = await query(
      `SELECT count(*), extract(epoch FROM max(completed_at))
       FROM entry_attempts WHERE completed_at >= to_timestamp(${String(endsAt)})`,
      "platform-postgres",
    );
    if (
      Number(recorded) === count ||
      Date.now() / 1000 > endsAt + END_SECONDS
    ) {
      return { seconds: Number(last) - endsAt, recorded: Number(recorded) };
    }
    await sleep(1000);
  }
}

/**
 * A room that works when its examination ends, by its `ends_at` or, when
 * `closed`, by the invigilator's close, followed to its end.
 */
async function finishRoom(short: boolean, closed: boolean) {
  const room = await waitingRoom(short ? 20 : 1000);
  // Admitted 10 s after the run starts, within the 15 s of the admission
  // budget, the room is working when its examination ends.
  const endsAt = new Date(Date.now() + 60_000).toISOString();
  if (!closed) {
    await asStaff("PATCH", `/v1/examinations/${room.examination}`, {
      closes_at: endsAt,
      ends_at: endsAt,
    });
  }
  const metrics = await runK6("admission.ts", { ...room, endsAt, closed }, 240);
  const { seconds, recorded } = await recordedEnd(
    Date.parse(endsAt) / 1000,
    room.entryTokens.length,
  );
  const among = `of ${counted(room.entryTokens.length, "candidates")}`;
  const shown = valueOf(metrics, "room_ended", "max") / 1000;
  const pages = closed
    ? `, the end pages of ${counted(valueOf(metrics, "pages_closed", "count"), among)} read of it ${(valueOf(metrics, "room_closed", "max") / 1000).toFixed(1)} s after it`
    : "";
  return {
    measured: `${counted(valueOf(metrics, "attempts_ended", "count"), among)} saw their attempt completed ${shown.toFixed(1)} s after the ${closed ? "close" : "end"}${pages}, and the instance recorded ${counted(recorded, "completions")}, the last ${seconds.toFixed(1)} s after it; ${counted(valueOf(metrics, "http_req_failed", "passes"), "requests")} failed`,
    met:
      met(metrics) &&
      recorded === room.entryTokens.length &&
      seconds <= END_SECONDS,
  };
}

export const finish: Check = {
  environment: "platform",
  async measure(short) {
    return [
      {
        of: "`platform/performance#A thousand candidates finish at once`",
        ...(await finishRoom(short, false)),
      },
      {
        of: "`platform/performance#A thousand candidates closed at once`",
        ...(await finishRoom(short, true)),
      },
    ];
  },
};

/** The times that a request of the staff takes, read every 100 ms. */
async function staffReads(path: string, count: number): Promise<number[]> {
  const times: number[] = [];
  for (let read = 0; read < count; read += 1) {
    const sent = performance.now();
    await asStaff("GET", path);
    times.push(performance.now() - sent);
    await sleep(100);
  }
  return times;
}

/** What an invigilator does with a waiting entry, and where its candidate waits. */
interface Decision {
  readonly act: "admission" | "refusal";
  readonly waitingOn: "platform" | "platform-2";
}

/**
 * The decision for the admission numbered `index`: the four in turn, so
 * that a short check makes each once.
 */
function decision(index: number): Decision {
  return {
    act: index % 4 < 2 ? "admission" : "refusal",
    waitingOn: index % 2 === 0 ? "platform" : "platform-2",
  };
}

/**
 * The milliseconds from `act` on an entry, through the first instance, to
 * the answer of its candidate's waiting request on `waitingOn`.
 */
async function decide(
  examination: string,
  { entry: id }: Entry,
  token: string,
  { act, waitingOn }: Decision,
): Promise<number> {
  const waiting = fetch(`${ADDRESSES[waitingOn]}${WAITING}`, {
    headers: { authorization: `Bearer ${token}` },
    signal: AbortSignal.timeout((WAIT_SECONDS + 10) * 1000),
  }).then(async (answer) => {
    const { state, ended } = (await answer.json()) as {
      state?: string;
      ended?: string;
    };
    if (act === "refusal" ? ended !== "refused" : state !== "admitted") {
      throw new Error(
        `the waiting request after the ${act} returned the state ${String(state)}, ended ${String(ended)}`,
      );
    }
    return performance.now();
  });
  await sleep(500);
  await asStaff("POST", `/v1/examinations/${examination}/entries/${id}/${act}`);
  const decided = performance.now();
  return Math.max(0, (await waiting) - decided);
}

export const platformWaits: Check = {
  environment: "platform",
  async measure(short) {
    const [held, admissions, reads] = short ? [20, 4, 10] : [1000, 12, 100];
    const { id, entries } = await publishExamination(held + admissions);
    const tokens = await entryTokens(entries);
    const path = `/v1/examinations/${id}`;
    // Read on both sides of the wait, so that a load of the host that comes
    // or goes meanwhile is among them.
    const before = await staffReads(path, reads);
    const holding = holdWaiting(
      "`platform/performance#More waiting requests than connections`",
      "platform",
      tokens
        .slice(admissions)
        .map((bearerToken) => ({ path: WAITING, bearerToken })),
    );
    await sleep(10_000);
    const meanwhile = await staffReads(path, reads);
    const decided: (Decision & { readonly time: number })[] = [];
    for (const [index, entryToDecide] of entries
      .slice(0, admissions)
      .entries()) {
      const made = decision(index);
      const time = await decide(id, entryToDecide, tokens[index] ?? "", made);
      decided.push({ ...made, time });
    }
    const times = (keep: (made: Decision) => boolean) =>
      decided.filter(keep).map(({ time }) => time);
    const waits = await holding;
    const slowest = Math.max(...before, ...(await staffReads(path, reads)));
    const typical = median(meanwhile);
    return [
      {
        of: waits.of,
        measured: `${waits.measured}; a staff request took ${typical.toFixed(1)} ms in the median with them, and ${slowest.toFixed(1)} ms at most without`,
        met: waits.met && typical <= slowest,
      },
      answered(
        "`platform/performance#Single admission`",
        times(
          ({ act, waitingOn }) =>
            act === "admission" && waitingOn === "platform",
        ),
        1000,
      ),
      answered(
        "`platform/performance#Single refusal`",
        times(({ act }) => act === "refusal"),
        1000,
      ),
      answered(
        "`platform/performance#Request held by another instance`",
        times(({ waitingOn }) => waitingOn === "platform-2"),
        1000,
      ),
    ];
  },
};
