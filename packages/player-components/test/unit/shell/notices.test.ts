import type { Refusal, Snapshot } from "@provatia/attempt-controller";
import type {
  AttemptId,
  ItemKey,
  ItemView,
  ProblemCode,
  RemainingTime,
  ResponseId,
} from "@provatia/kernel-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { movesWith, snapshotAt } from "../../../samples/attempts.ts";
import { type ProvatiaNotices } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";

/** The English words of the notices. */
const STRINGS = ENGLISH.strings.notices;

/** Notices that have shown `snapshot`. */
async function placed(
  snapshot: Snapshot = snapshotAt("I1"),
): Promise<ProvatiaNotices> {
  const notices = document.createElement("provatia-notices");
  notices.snapshot = snapshot;
  placeInPage(notices);
  await notices.updateComplete;
  return notices;
}

/** What `notices` tells. */
function told(notices: ProvatiaNotices): string[] {
  return [...(notices.shadowRoot?.querySelectorAll("p") ?? [])].map((notice) =>
    notice.textContent.trim(),
  );
}

/** How long the times of `before` took to fall to those of `next`. */
function secondsBetween(before: Snapshot | undefined, next: Snapshot): number {
  const fallen = (before?.timers ?? []).map(({ identifier, seconds }) => {
    const left = next.timers.find((timer) => timer.identifier === identifier);
    return seconds - (left?.seconds ?? seconds);
  });
  const untilEnd = before?.untilDeliveryEnd ?? 0;
  return Math.max(0, untilEnd - (next.untilDeliveryEnd ?? untilEnd), ...fallen);
}

/**
 * What `notices` tells once it has shown `snapshot`, `seconds` after the one
 * before: as long as its times took to pass, unless given.
 */
async function after(
  notices: ProvatiaNotices,
  snapshot: Snapshot,
  seconds = secondsBetween(notices.snapshot, snapshot),
): Promise<string[]> {
  vi.advanceTimersByTime(seconds * 1_000);
  notices.snapshot = snapshot;
  await notices.updateComplete;
  return told(notices);
}

/** The time left in the test, or in the section "Warm-up". */
function left(
  seconds: number,
  unit: "test" | "section" = "test",
): RemainingTime {
  return unit === "test"
    ? {
        unit,
        identifier: "planets",
        title: "The planets",
        seconds,
        running: true,
      }
    : { unit, identifier: "S1", title: "Warm-up", seconds, running: true };
}

/**
 * The kernel's refusal with `code` of an answer to `item`, or without one that
 * another answer, given elsewhere, has taken its place.
 */
function refusalOf(item: string, code?: ProblemCode): Refusal {
  return {
    item: item as ItemKey,
    response: "RESPONSE" as ResponseId,
    value: { base: null },
    problem: code && {
      type: "about:blank",
      title: "",
      status: 409,
      code,
      detail: "",
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

test("the notices are a status from the start, which announces each notice by itself", async () => {
  const notices = await placed();
  const status = notices.shadowRoot?.querySelector('[role="status"]');
  expect(status?.getAttribute("aria-atomic")).toBe("false");
  expect(told(notices)).toEqual([]);
  notices.locale = INDONESIAN;
  await notices.updateComplete;
  expect(status?.getAttribute("lang")).toBe("id");
});

/** player/shell#Connection back at once */
test("a connection back within 3 seconds is not told of", async () => {
  const notices = await placed();
  expect(
    await after(notices, snapshotAt("I1", { isConnected: false })),
  ).toEqual([]);
  await vi.advanceTimersByTimeAsync(2_900);
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
  await vi.advanceTimersByTimeAsync(10_000);
  expect(told(notices)).toEqual([]);
});

test("a lost connection is told of until it is back, and once every answer is saved, that it is, for 6 seconds", async () => {
  const notices = await placed();
  notices.snapshot = snapshotAt("I1", { isConnected: false, isHolding: true });
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.offline]);
  // The connection is back, and an answer is on its way.
  expect(await after(notices, snapshotAt("I1", { isHolding: true }))).toEqual(
    [],
  );
  // It is lost once more before the answer has arrived.
  expect(
    await after(
      notices,
      snapshotAt("I1", { isConnected: false, isHolding: true }),
    ),
  ).toEqual([STRINGS.offline]);
  expect(await after(notices, snapshotAt("I1"))).toEqual([STRINGS.online]);
  await vi.advanceTimersByTimeAsync(6_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([]);
});

/** player/shell#Connection back during a pause */
test("a connection that comes back while the test is paused is no longer told as lost, though an answer is held until the pause is over", async () => {
  const notices = await placed();
  const holding = { isHolding: true, state: "suspended" } as const;
  notices.snapshot = snapshotAt("I1", { ...holding, isConnected: false });
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toContain(STRINGS.offlineSuspended);
  const back = await after(notices, snapshotAt("I1", holding));
  expect(back).toEqual([STRINGS.suspendedUnsent]);
  await vi.advanceTimersByTimeAsync(600_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual(back);
  expect(await after(notices, snapshotAt("I1"))).toEqual([
    STRINGS.online,
    STRINGS.resumed,
  ]);
});

/** player/shell#Test ended without a connection */
test("after the end a lost connection is told as long as an answer is still to be sent, and does not ask to go on answering", async () => {
  const notices = await placed();
  const over = { state: "completed", isConnected: false } as const;
  notices.snapshot = snapshotAt("I1", { ...over, isHolding: true });
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.offlineOver]);
  expect(await after(notices, snapshotAt("I1", over))).toEqual([]);
  // A comment is saved apart from the answers.
  notices.comments = "saving";
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.offlineOver]);
});

/** player/shell#Connection that comes and goes during a pause */
test("where an answer cannot be sent and the kernel can still be read, a lost connection is told once in a pause, and again after it", async () => {
  const notices = await placed();
  const reads = { isHolding: true, state: "suspended" } as const;
  const writes = { ...reads, isConnected: false } as const;
  notices.snapshot = snapshotAt("I1", writes);
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([
    STRINGS.offlineSuspended,
    STRINGS.suspendedUnsent,
  ]);
  const changed = vi.fn();
  const observer = new MutationObserver(changed);
  await after(notices, snapshotAt("I1", reads));
  observer.observe(notices.renderRoot, { childList: true, subtree: true });
  for (let turn = 0; turn < 3; turn += 1) {
    await after(notices, snapshotAt("I1", writes));
    await vi.advanceTimersByTimeAsync(20_000);
    await after(notices, snapshotAt("I1", reads));
  }
  expect(told(notices)).toEqual([STRINGS.suspendedUnsent]);
  expect(changed).not.toHaveBeenCalled();
  observer.disconnect();
  expect(
    await after(
      notices,
      snapshotAt("I1", { isHolding: true, isConnected: false }),
    ),
  ).toEqual([STRINGS.offline, STRINGS.resumed]);
});

test("on a break neither the connection nor the suspension is told, which the screen of the break tells", async () => {
  const notices = await placed();
  notices.snapshot = snapshotAt("I1", { isConnected: false });
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.offline]);
  expect(
    await after(
      notices,
      snapshotAt("I1", {
        isConnected: false,
        state: "suspended",
        breaks: { state: "running", secondsLeft: 600 },
      }),
    ),
  ).toEqual([]);
});

/**
 * player/shell#Answer on its way at a pause
 * player/shell#Answer that does not go during a pause
 */
test.each([
  ["an answer", { isHolding: true }, undefined],
  ["a comment", {}, "saving"],
] as const)(
  "a pause says that the answers are kept once the kernel has them all, and of %s that has not arrived after a second that it is not saved yet, once",
  async (_, change, comments) => {
    const notices = await placed();
    const paused = { state: "suspended" } as const;
    notices.comments = comments;
    expect(
      await after(notices, snapshotAt("I1", { ...paused, ...change })),
    ).toEqual([]);
    await vi.advanceTimersByTimeAsync(900);
    await notices.updateComplete;
    expect(told(notices)).toEqual([]);
    notices.comments = undefined;
    expect(await after(notices, snapshotAt("I1", paused))).toEqual([
      STRINGS.suspended,
    ]);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(told(notices)).toEqual([STRINGS.suspended]);

    await after(notices, snapshotAt("I1"));
    await vi.advanceTimersByTimeAsync(6_000);
    notices.comments = comments;
    await after(notices, snapshotAt("I1", { ...paused, ...change }));
    await vi.advanceTimersByTimeAsync(1_000);
    await notices.updateComplete;
    expect(told(notices)).toEqual([STRINGS.suspendedUnsent]);
    const changes: MutationRecord[] = [];
    const observer = new MutationObserver((records) => {
      changes.push(...records);
    });
    observer.observe(notices.renderRoot, {
      characterData: true,
      childList: true,
      subtree: true,
    });
    for (let tries = 0; tries < 5; tries += 1) {
      await after(
        notices,
        snapshotAt("I1", {
          ...paused,
          ...change,
          hasUnstored: tries % 2 === 1,
        }),
      );
      await vi.advanceTimersByTimeAsync(20_000);
    }
    observer.disconnect();
    expect(changes).toEqual([]);
    expect(told(notices)).toEqual([STRINGS.suspendedUnsent]);
    notices.comments = undefined;
    expect(await after(notices, snapshotAt("I1", paused))).toEqual([
      STRINGS.suspended,
    ]);
  },
);

/** player/shell#End of a pause */
test("that a pause is over is told for some seconds, and not after a break, which tells it itself", async () => {
  const notices = await placed();
  await after(notices, snapshotAt("I1", { state: "suspended" }));
  expect(await after(notices, snapshotAt("I1"))).toEqual([STRINGS.resumed]);
  await vi.advanceTimersByTimeAsync(5_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.resumed]);
  await vi.advanceTimersByTimeAsync(1_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([]);

  await after(notices, snapshotAt("I1", { state: "suspended" }));
  await after(notices, snapshotAt("I1"));
  expect(
    await after(notices, snapshotAt("I1", { state: "suspended" })),
  ).toEqual([STRINGS.suspended]);

  await after(
    notices,
    snapshotAt("I1", {
      state: "suspended",
      breaks: { state: "running", secondsLeft: 600 },
    }),
  );
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);

  // One that the pause ended, or that was over before it.
  notices.isAway = true;
  await after(notices, snapshotAt("I1", { state: "suspended" }));
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
});

/**
 * player/shell#Pause in a test that closes for everyone
 * player/shell#Pause days before the delivery's end
 */
test("a pause stands beside the time until the test closes for everyone, within a day of it, which changes seldom", async () => {
  const notices = await placed();
  const closes = async (untilDeliveryEnd: number) => {
    const texts = await after(
      notices,
      snapshotAt("I1", { state: "suspended", untilDeliveryEnd }),
    );
    expect(texts).toContain(STRINGS.suspended);
    return texts.slice(texts.indexOf(STRINGS.suspended) + 1);
  };
  for (const [seconds, time] of [
    [3 * 86_400, undefined],
    [86_400, undefined],
    [86_340, "23 hours"],
    [7_199, "2 hours"],
    [7_140, "1 hour"],
    [3_600, "1 hour"],
    [3_540, "55 minutes"],
    [720, "10 minutes"],
    [600, "10 minutes"],
    [540, "9 minutes"],
    [1, "1 minute"],
    [0, undefined],
  ] as const) {
    expect(await closes(seconds)).toEqual(
      time === undefined ? [] : [STRINGS.closes(time)],
    );
  }
});

/** player/shell#Kernel busy for a moment */
test("a request the kernel cannot take for now is told of while it waits, in place of its taking long", async () => {
  const notices = await placed();
  notices.asked = "move";
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.slow]);
  expect(
    await after(notices, snapshotAt("I1", { isUnavailable: true })),
  ).toEqual([STRINGS.unavailable]);
  notices.asked = undefined;
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
});

/** player/shell#Time up while the kernel is busy */
test("once the time is up while the kernel takes no request, the candidate is told what counts", async () => {
  const notices = await placed();
  const busy = { isUnavailable: true, isHolding: true };
  expect(
    await after(notices, snapshotAt("I1", { ...busy, timers: [left(0)] })),
  ).toEqual([STRINGS.unavailableTimeUp]);
});

/** player/shell#Tenant suspended while a candidate answers */
test("that the operator has suspended the tenant is told until it is reinstated, in place of what was asked for taking long", async () => {
  const notices = await placed();
  notices.asked = "move";
  await vi.advanceTimersByTimeAsync(3_000);
  expect(
    await after(notices, snapshotAt("I1", { isTenantSuspended: true })),
  ).toEqual([STRINGS.tenantSuspended]);
  notices.asked = undefined;
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
});

test("a candidate who was offline is told of the suspended tenant alone once the kernel answers", async () => {
  const notices = await placed();
  const holding = { isHolding: true };
  notices.snapshot = snapshotAt("I1", { ...holding, isConnected: false });
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.offline]);
  expect(
    await after(
      notices,
      snapshotAt("I1", { ...holding, isTenantSuspended: true }),
    ),
  ).toEqual([STRINGS.tenantSuspended]);
});

test("without a connection, the candidate is told what becomes of what they asked for, and of an answer the device does not hold", async () => {
  const notices = await placed();
  const offline = { isConnected: false, isHolding: true };
  notices.snapshot = snapshotAt("I1", offline);
  await vi.advanceTimersByTimeAsync(3_000);
  for (const [asked, text] of [
    ["move", STRINGS.offlineMove],
    ["end", STRINGS.offlineEnd],
  ] as const) {
    notices.asked = asked;
    await notices.updateComplete;
    expect(told(notices)).toEqual([text]);
  }
  expect(
    await after(notices, snapshotAt("I1", { ...offline, hasUnstored: true })),
  ).toEqual([STRINGS.offlineUnstored]);
});

/** player/shell#Test busy while the storage of the device is full */
test.each([
  ["busy", { isUnavailable: true }, "unavailable"],
  ["of a suspended service", { isTenantSuspended: true }, "tenantSuspended"],
] as const)(
  "while the test is %s, nobody is told that an answer is kept which the device did not take",
  async (_, state, notice) => {
    const notices = await placed();
    const holding = { ...state, isHolding: true };
    expect(await after(notices, snapshotAt("I1", holding))).toEqual([
      STRINGS[notice],
    ]);
    expect(
      await after(notices, snapshotAt("I1", { ...holding, hasUnstored: true })),
    ).toEqual([STRINGS[`${notice}Unstored`]]);
  },
);

/** player/shell#Part of the test that ends while offline */
test("once the time is up without a connection, the candidate is told so, and no longer to keep answering", async () => {
  const notices = await placed();
  const offline = { isConnected: false, isHolding: true };
  notices.snapshot = snapshotAt("I1", {
    ...offline,
    timers: [left(1)],
  });
  await vi.advanceTimersByTimeAsync(3_000);
  expect(told(notices)).toContain(STRINGS.offline);
  expect(
    await after(notices, snapshotAt("I1", { ...offline, timers: [left(0)] })),
  ).toEqual([STRINGS.offlineTimeUp]);
  expect(
    await after(notices, snapshotAt("I1", { ...offline, untilDeliveryEnd: 0 })),
  ).toEqual([STRINGS.offlineTimeUp]);
});

/** player/shell#Next on a slow network */
test("what the candidate asked for is said to go on by itself once it has taken 3 seconds, unless the connection is gone", async () => {
  const notices = await placed();
  notices.asked = "move";
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
  await vi.advanceTimersByTimeAsync(2_900);
  expect(told(notices)).toEqual([]);
  await vi.advanceTimersByTimeAsync(200);
  expect(told(notices)).toEqual([STRINGS.slow]);
  expect(
    await after(notices, snapshotAt("I1", { isConnected: false })),
  ).toEqual([]);
  await vi.advanceTimersByTimeAsync(3_100);
  expect(told(notices)).toEqual([STRINGS.offlineMove]);
  notices.asked = undefined;
  expect(await after(notices, snapshotAt("I2"))).toEqual([STRINGS.online]);
});

/** player/shell#Comment on its way as the connection is back */
test("everything is said to be saved once the comments are too, and is not where one was lost", async () => {
  const notices = await placed();
  const offline = snapshotAt("I1", { isConnected: false });
  notices.comments = "saving";
  await after(notices, offline);
  await vi.advanceTimersByTimeAsync(3_000);
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
  notices.comments = undefined;
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.online]);

  notices.comments = "saving";
  await after(notices, offline);
  await vi.advanceTimersByTimeAsync(3_000);
  await after(notices, snapshotAt("I1"));
  notices.comments = "unsaved";
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.onlineUnsaved]);
});

test("what waits to be told is told also where the notices have moved in the page meanwhile", async () => {
  const notices = await placed();
  notices.asked = "move";
  notices.snapshot = snapshotAt("I1", { isConnected: false });
  await notices.updateComplete;
  document.body.append(notices);
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.offlineMove]);
  // Back, with an answer on its way, for which the move waits.
  expect(await after(notices, snapshotAt("I1", { isHolding: true }))).toEqual([
    STRINGS.slow,
  ]);
});

/** player/shell#Page before the end that never loads */
test("a page that has not loaded for 30 seconds is told, with what to do, unless this page alone holds an answer", async () => {
  const notices = await placed();
  notices.asked = "check";
  await after(notices, snapshotAt("I1"));
  await vi.advanceTimersByTimeAsync(3_000);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.slow]);
  await vi.advanceTimersByTimeAsync(26_900);
  expect(told(notices)).toEqual([STRINGS.slow]);
  await vi.advanceTimersByTimeAsync(200);
  await notices.updateComplete;
  expect(told(notices)).toEqual([STRINGS.unloaded]);
  expect(await after(notices, snapshotAt("I1", { hasUnstored: true }))).toEqual(
    [STRINGS.slow],
  );
  notices.asked = undefined;
  expect(await after(notices, snapshotAt("I1"))).toEqual([]);
});

/** player/shell#Five minutes remaining */
test("5 minutes left in the test are told once, for a minute", async () => {
  const notices = await placed(snapshotAt("I1", { timers: [left(301)] }));
  expect(told(notices)).toEqual([]);
  const at = (seconds: number) =>
    after(notices, snapshotAt("I1", { timers: [left(seconds)] }));
  expect(await at(300)).toEqual([STRINGS.timeLeft("5 minutes")]);
  expect(await at(241)).toEqual([STRINGS.timeLeft("5 minutes")]);
  expect(await at(240)).toEqual([]);
  expect(await at(200)).toEqual([]);
});

/**
 * player/shell#Minute the delivery states
 * platform/attempt-settings#Warning one minute before the end
 */
test("where the kernel gives 1 warning minute, nothing is told at 5 minutes, and 1 minute is told once", async () => {
  const notices = await placed(
    snapshotAt("I1", { timers: [left(301)], timeWarningMinutes: 1 }),
  );
  const at = (seconds: number) =>
    after(
      notices,
      snapshotAt("I1", { timers: [left(seconds)], timeWarningMinutes: 1 }),
    );
  expect(await at(300)).toEqual([]);
  expect(await at(61)).toEqual([]);
  expect(await at(60)).toEqual([STRINGS.timeLeft("1 minute")]);
});

/** player/shell#Entering with less than five minutes */
test("a part entered with less than 5 minutes is told with the minutes it has", async () => {
  const notices = await placed(snapshotAt("I1", { timers: [left(3600)] }));
  expect(
    await after(
      notices,
      snapshotAt("I2", { timers: [left(3600), left(120, "section")] }),
    ),
  ).toEqual([STRINGS.timeLeftFor("2 minutes", "Warm-up")]);
});

/** player/shell#Entering with less than a minute */
test("a time that appears with less than a minute, or between two minutes, is told to the second, until half of it has gone", async () => {
  const notices = await placed(snapshotAt("I1", { timers: [left(12)] }));
  const at = (seconds: number) =>
    after(notices, snapshotAt("I1", { timers: [left(seconds)] }));
  expect(told(notices)).toEqual([STRINGS.timeLeft("12 seconds")]);
  expect(await at(7)).toEqual([STRINGS.timeLeft("12 seconds")]);
  expect(await at(6)).toEqual([]);
  const between = await placed(snapshotAt("I2", { timers: [left(89.2)] }));
  expect(told(between)).toEqual([STRINGS.timeLeft("1 minute, 30 seconds")]);
});

test("the minutes of each part are told where another of its title was told before, or holds it", async () => {
  const minutes = (count: number) =>
    STRINGS.timeLeftFor(`${String(count)} minutes`, "Warm-up");
  const second = { ...left(180, "section"), identifier: "S2" };
  const at = (item: string, ...timers: readonly RemainingTime[]) =>
    snapshotAt(item, { timers });
  const notices = await placed(at("I1", left(240, "section")));
  expect(told(notices)).toEqual([minutes(4)]);
  expect(await after(notices, at("I2", second))).toEqual([minutes(3)]);
  const nested = await placed(at("I1", left(240, "section"), second));
  expect(told(nested)).toEqual([minutes(3), minutes(4)]);
});

/**
 * player/shell#Five minutes until the delivery's end
 * player/shell#End moved later after the notice
 */
test("5 minutes until the delivery's end are told, and again when they come a second time after it is moved later", async () => {
  const timers = [left(1800)];
  const notices = await placed(
    snapshotAt("I1", { timers, untilDeliveryEnd: 301 }),
  );
  const at = (untilDeliveryEnd: number) =>
    after(notices, snapshotAt("I1", { timers, untilDeliveryEnd }));
  expect(await at(300)).toEqual([STRINGS.timeLeft("5 minutes")]);
  expect(await at(1200)).toEqual([
    `${STRINGS.moreTime} ${STRINGS.timeLeft("20 minutes")}`,
  ]);
  expect(await at(300)).toEqual([STRINGS.timeLeft("5 minutes")]);
});

test("the end of a part's time is told by its title until the candidate moves on", async () => {
  const notices = await placed(
    snapshotAt("I1", { timers: [left(1800), left(1, "section")] }),
  );
  const elapsed = {
    timers: [left(1799)],
    positionChange: "time_limit_elapsed",
  } as const;
  const ended = [STRINGS.ended("Warm-up")];
  expect(await after(notices, snapshotAt("I2", elapsed))).toEqual(ended);
  expect(await after(notices, snapshotAt("I2", elapsed))).toEqual(ended);
  expect(
    await after(notices, snapshotAt("I3", { timers: [left(1700)] })),
  ).toEqual([]);
});

/** player/shell#Time granted within the warning minutes */
test("a grant of time within the warning minutes is told of in the place of what was left before", async () => {
  const at = (seconds: number) => snapshotAt("I1", { timers: [left(seconds)] });
  const notices = await placed(at(120));
  expect(told(notices)).toEqual([STRINGS.timeLeft("2 minutes")]);
  expect(await after(notices, at(110))).toEqual([
    STRINGS.timeLeft("2 minutes"),
  ]);
  const granted = [
    `${STRINGS.moreTime} ${STRINGS.timeLeft("3 minutes, 50 seconds")}`,
  ];
  expect(await after(notices, at(230), 0)).toEqual(granted);
  expect(await after(notices, at(171))).toEqual(granted);
  expect(await after(notices, at(170))).toEqual([]);
});

/** player/shell#End moved earlier */
test("an end that is moved, or set where there was none, is told of with the minutes left", async () => {
  const at = (untilDeliveryEnd: number | undefined, seconds?: number) =>
    snapshotAt("I1", {
      untilDeliveryEnd,
      timers: seconds === undefined ? [] : [left(seconds)],
    });
  const notices = await placed(at(7_200));
  expect(await after(notices, at(7_140))).toEqual([]);
  expect(await after(notices, at(2_370), 1)).toEqual([
    `${STRINGS.lessTime} ${STRINGS.timeLeft("39 minutes")}`,
  ]);
  notices.locale = INDONESIAN;
  expect(await after(notices, at(6_310), 1)).toEqual([
    "Waktu Anda bertambah. Tinggal 1 jam, 45 menit. Saat waktu habis, Anda tidak perlu menekan apa pun: semua jawaban yang sudah tersimpan tetap ada.",
  ]);

  const endless = await placed(at(undefined));
  expect(await after(endless, at(600))).toEqual([
    `${STRINGS.lessTime} ${STRINGS.timeLeft("10 minutes")}`,
  ]);
  // The test's own time ends it first, whatever becomes of the end.
  const limited = await placed(at(7_200, 900));
  expect(await after(limited, at(3_600, 899), 1)).toEqual([]);
});

/** player/shell#End moved past the time of the last test part */
test("an end that is moved past the time of the last part is told of with the minutes of the part", async () => {
  const at = (seconds: number, untilDeliveryEnd: number, isFirst: boolean) =>
    snapshotAt("I1", {
      timers: [left(seconds, "section")],
      untilDeliveryEnd,
      deliveryEndComesFirst: isFirst,
    });
  const notices = await placed(at(1_200, 300, true));
  expect(told(notices)).toEqual([STRINGS.timeLeft("5 minutes")]);
  expect(await after(notices, at(1_199, 11_099, false), 1)).toEqual([
    `${STRINGS.moreTime} ${STRINGS.timeLeftFor("19 minutes", "Warm-up")}`,
  ]);
  // The end comes nearer, and nobody comes to it.
  const second = await placed(at(1_200, 11_099, false));
  expect(await after(second, at(1_199, 1_800, false), 1)).toEqual([]);
});

/** player/shell#Test without a time limit days before the delivery's end */
test("an end that comes within a day by passing is no change, and one moved there is", async () => {
  const at = (untilDeliveryEnd: number) =>
    snapshotAt("I1", { untilDeliveryEnd });
  const notices = await placed(at(86_401));
  expect(await after(notices, at(86_399))).toEqual([]);
  const moved = await placed(at(259_200));
  expect(await after(moved, at(3_600), 1)).toEqual([
    `${STRINGS.lessTime} ${STRINGS.timeLeft("1 hour")}`,
  ]);
});

test("what the network adds to a time, a time that stands still, and one that passed while the device slept are no change", async () => {
  const at = (seconds: number, running = true) =>
    snapshotAt("I1", { timers: [{ ...left(seconds), running }] });
  const notices = await placed(at(3_600));
  expect(await after(notices, at(3_625), 4)).toEqual([]);
  expect(await after(notices, at(3_624, false), 1)).toEqual([]);
  expect(await after(notices, at(3_624), 600)).toEqual([]);
  // The clock of the wall alone goes on in a device that sleeps.
  vi.setSystemTime(Date.now() + 900_000);
  expect(await after(notices, at(2_723), 1)).toEqual([]);
});

/** player/shell#Timer of a test part without a title */
test("a test part without a title is told of by its number, in the locale's words", async () => {
  const part = (number: number, seconds: number): RemainingTime => ({
    unit: "test_part",
    identifier: `TP${String(number)}`,
    number,
    seconds,
    running: true,
  });
  const notices = await placed(
    snapshotAt("I1", { timers: [left(1800), part(1, 45)] }),
  );
  expect(told(notices)).toEqual(["45 seconds left for Part 1."]);
  notices.locale = INDONESIAN;
  expect(
    await after(
      notices,
      snapshotAt("I2", {
        timers: [left(1755), part(2, 900)],
        positionChange: "time_limit_elapsed",
      }),
    ),
  ).toEqual([
    "Waktu untuk Bagian 1 habis. Jawaban Anda yang sudah tersimpan di sana tetap ada.",
  ]);
});

/** player/shell#Question closed by the end of a time */
test("the end of a time that leaves the candidate at a question it closed is told while that question is on screen", async () => {
  const at = (item: string, state: ItemView["item_state"], seconds: number) =>
    snapshotAt(item, {
      item: { item, item_state: state, moves: movesWith({}) } as ItemView,
      timers: [left(1800), left(seconds, "section")],
    });
  const ended = [STRINGS.ended("Warm-up")];
  const notices = await placed(at("I1", "interacting", 1));
  // The time runs out on the device before the kernel has said so.
  expect(await after(notices, at("I1", "interacting", 0))).toEqual([]);
  expect(await after(notices, at("I1", "closed", 0))).toEqual(ended);
  const elsewhere = snapshotAt("I3", { timers: [left(1800)] });
  expect(await after(notices, elsewhere)).toEqual([]);
  expect(await after(notices, at("I2", "closed", 0))).toEqual(ended);
  // A question closed by its last submission has had time enough.
  expect(told(await placed(at("I4", "closed", 900)))).toEqual([]);
});

test("the minutes and the end of a question's own time are told by its number, in the locale's words", async () => {
  const at = (number: number, ...timers: readonly RemainingTime[]) =>
    snapshotAt(`I${String(number)}`, {
      item: {
        item: `I${String(number)}`,
        number,
        moves: movesWith({}),
      } as ItemView,
      timers,
    });
  const own = (identifier: string): RemainingTime => ({
    unit: "item",
    identifier,
    title: "Answer: Mars",
    seconds: 45,
    running: true,
  });
  const notices = await placed(at(1, own("I1")));
  expect(told(notices)).toEqual(["45 seconds left for question 1."]);
  const next = {
    ...at(2, own("I2")),
    positionChange: "time_limit_elapsed",
  } as const;
  expect(await after(notices, next)).toEqual([
    "The time for question 1 is up. What you had saved there is kept.",
    "45 seconds left for question 2.",
  ]);
  notices.locale = INDONESIAN;
  await notices.updateComplete;
  expect(told(notices)).toEqual([
    "Waktu untuk soal 1 habis. Jawaban Anda yang sudah tersimpan di sana tetap ada.",
    "Tinggal 45 detik untuk soal 2.",
  ]);
});

test("an answer refused to a question the candidate has left is told by its place until they move on", async () => {
  const notices = await placed();
  await after(notices, snapshotAt("I2"));
  const refusals = [refusalOf("I1", "item_not_open")];
  const closed = [STRINGS.unsaved.closed({ first: 1, last: 1 })];
  expect(await after(notices, snapshotAt("I2", { refusals }))).toEqual(closed);
  expect(await after(notices, snapshotAt("I2", { refusals }))).toEqual(closed);
  expect(await after(notices, snapshotAt("I3", { refusals }))).toEqual([]);
});

test("an answer refused to the question on screen is told until it is given again, and over a move by the kernel", async () => {
  const RESPONSE = "RESPONSE" as ResponseId;
  const notices = await placed();
  const refusals = [refusalOf("I1", "item_not_open")];
  const refused = { refusals, saves: { [RESPONSE]: "refused" } } as const;
  const closed = [STRINGS.unsaved.closed({ first: 1, last: 1 })];
  expect(await after(notices, snapshotAt("I1", refused))).toEqual(closed);
  expect(await after(notices, snapshotAt("I2", { refusals }))).toEqual(closed);

  const again = await placed();
  expect(await after(again, snapshotAt("I1", refused))).toEqual(closed);
  expect(
    await after(
      again,
      snapshotAt("I1", { refusals, saves: { [RESPONSE]: "held" } }),
    ),
  ).toEqual([]);
});

/** player/shell#Refused answer that is still to be given */
test("an answer refused to a question that still takes one is asked for again at every question, until it is given", async () => {
  const RESPONSE = "RESPONSE" as ResponseId;
  const notices = await placed();
  const refusals = [refusalOf("I1", "invalid_response")];
  const refused = { refusals, refusedItems: ["I1" as ItemKey] };
  const other = [STRINGS.unsaved.other({ first: 1, last: 1 })];
  for (const item of ["I1", "I2", "I3"]) {
    expect(await after(notices, snapshotAt(item, refused))).toEqual(other);
  }
  expect(
    await after(
      notices,
      snapshotAt("I1", { refusals, saves: { [RESPONSE]: "held" } }),
    ),
  ).toEqual([]);
});

/** player/shell#Question that closes while the candidate types */
test.each(["awaiting_opening", "awaiting_stage", "item_not_open"] as const)(
  "an answer refused as %s is not asked for again, as its question has closed",
  async (code) => {
    const notices = await placed();
    const refusals = [refusalOf("I1", code)];
    expect(await after(notices, snapshotAt("I1", { refusals }))).toEqual([
      STRINGS.unsaved.closed({ first: 1, last: 1 }),
    ]);
  },
);

/** player/shell#Question answered on another device since */
test("an answer in whose place another device's is kept is told of by its question", async () => {
  const notices = await placed();
  const refusals = [refusalOf("I3")];
  expect(await after(notices, snapshotAt("I1", { refusals }))).toEqual([
    STRINGS.unsaved.elsewhere({ first: 3, last: 3 }),
  ]);
});

test("an answer refused as the attempt ended is told of once, with the place the question had", async () => {
  const notices = await placed(snapshotAt("I3"));
  const refusal = refusalOf("I3", "attempt_not_in_progress");
  expect(
    await after(
      notices,
      snapshotAt("I3", {
        state: "completed",
        item: undefined,
        refusals: [refusal, refusal],
      }),
    ),
  ).toEqual([STRINGS.unsaved.ended({ first: 3, last: 3 })]);
});

test("of a second attempt its own refusals are told, and nothing of the first", async () => {
  const notices = await placed(
    snapshotAt("I1", { refusals: [refusalOf("I1", "item_not_open")] }),
  );
  expect(
    await after(
      notices,
      snapshotAt("I2", {
        attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvx" as AttemptId,
        refusals: [refusalOf("I2", "attempt_not_in_progress")],
      }),
    ),
  ).toEqual([STRINGS.unsaved.ended({ first: 2, last: 2 })]);
});

test("an answer that breaks a constraint, and one no longer sent, are told while they last", async () => {
  const RESPONSE = "RESPONSE" as ResponseId;
  const broken = {
    brokenConstraints: { [RESPONSE]: ["min_choices"] },
  } as const;
  for (const [changed, text] of [
    [broken, STRINGS.invalid],
    [
      { unsentItems: ["I1" as ItemKey], isHolding: true },
      STRINGS.unsent({ first: 1, last: 1 }),
    ],
  ] as const) {
    const notices = await placed();
    expect(await after(notices, snapshotAt("I1", changed))).toEqual([text]);
    expect(await after(notices, snapshotAt("I1"))).toEqual([]);
  }
  // The refusal that names the constraint tells the same once.
  const refusals = [refusalOf("I1", "invalid_response")];
  expect(
    await after(await placed(), snapshotAt("I1", { ...broken, refusals })),
  ).toEqual([STRINGS.invalid]);
});

/** player/shell#Connection back with an answer refused */
test("a connection that is back with an answer refused is not said to have saved everything", async () => {
  const notices = await placed();
  notices.snapshot = snapshotAt("I1", { isConnected: false, isHolding: true });
  await vi.advanceTimersByTimeAsync(3_000);
  const refusals = [refusalOf("I1", "item_not_open")];
  expect(
    await after(
      notices,
      snapshotAt("I1", {
        refusals,
        hasRefused: true,
        saves: { ["RESPONSE" as ResponseId]: "refused" },
      }),
    ),
  ).toEqual([
    STRINGS.unsaved.closed({ first: 1, last: 1 }),
    STRINGS.onlineUnsaved,
  ]);
});

test("a connection that is back with an answer no longer sent is not said to be gone", async () => {
  const notices = await placed();
  notices.snapshot = snapshotAt("I1", { isConnected: false, isHolding: true });
  await vi.advanceTimersByTimeAsync(3_000);
  expect(
    await after(
      notices,
      snapshotAt("I1", { isHolding: true, unsentItems: ["I1" as ItemKey] }),
    ),
  ).toEqual([STRINGS.unsent({ first: 1, last: 1 })]);
});

/** player/shell#Next before the minimum time */
test.each([
  ["test_end", 1_200, "Tes baru bisa diakhiri 20 menit lagi."],
  ["test_part_end", 60.001, "Bagian berikutnya baru bisa dibuka 2 menit lagi."],
  ["move", 59.001, "Anda baru bisa lanjut 1 menit lagi."],
  ["move", 0.4, "Anda baru bisa lanjut 1 detik lagi."],
] as const)(
  "%s: what a minimum time holds back for %d seconds is told in whole minutes or seconds, rounded up",
  async (holds, seconds, text) => {
    const notices = await placed();
    notices.locale = INDONESIAN;
    notices.held = { holds, seconds };
    await notices.updateComplete;
    expect(told(notices).join()).toMatch(new RegExp(`^${text}`, "u"));
  },
);

/**
 * player/shell#Move allowed once the minimum time has passed
 * player/shell#End and next part allowed once the minimum time has passed
 */
test.each([
  [
    "move",
    "You can go on in 45 seconds, not before.",
    "You can go on now.",
    "Sekarang Anda sudah bisa lanjut.",
  ],
  [
    "test_part_end",
    "You can go to the next part in 45 seconds, not before. Until then, you can go on with your answers.",
    "You can go to the next part now.",
    "Sekarang bagian berikutnya sudah bisa dibuka.",
  ],
  [
    "test_end",
    "You can end the test in 45 seconds, not before. Until then, you can go on with your answers.",
    "You can end the test now.",
    "Sekarang tes sudah bisa diakhiri.",
  ],
] as const)(
  "%s: what a minimum time held back is told as allowed in the same notice once the seconds told have passed, and not before",
  async (holds, until, now, nowInIndonesian) => {
    const notices = await placed();
    notices.held = { holds, seconds: 44.2 };
    await notices.updateComplete;
    const [notice] = notices.shadowRoot?.querySelectorAll("p") ?? [];
    await vi.advanceTimersByTimeAsync(45_000);
    expect(told(notices)).toEqual([until]);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(told(notices)).toEqual([now]);
    expect(notices.shadowRoot?.querySelector("p")).toBe(notice);
    notices.locale = INDONESIAN;
    await notices.updateComplete;
    expect(told(notices)).toEqual([nowInIndonesian]);
    notices.held = { holds, seconds: 44.2 };
    notices.locale = ENGLISH;
    await notices.updateComplete;
    expect(told(notices)).toEqual([until]);
  },
);

/** player/shell#Attempt suspended while a minimum time holds */
test("a minimum time stands still while the attempt is suspended, and one that has passed stays so", async () => {
  const notices = await placed();
  notices.held = { holds: "move", seconds: 45 };
  await notices.updateComplete;
  await vi.advanceTimersByTimeAsync(40_000);
  await after(notices, snapshotAt("I1", { state: "suspended" }));
  await vi.advanceTimersByTimeAsync(60_000);
  const until = STRINGS.moveAfterMinimumTime("45 seconds");
  expect(await after(notices, snapshotAt("I1"))).toEqual([
    until,
    STRINGS.resumed,
  ]);
  await vi.advanceTimersByTimeAsync(45_000);
  expect(told(notices)).toEqual([until]);
  await vi.advanceTimersByTimeAsync(1_000);
  expect(told(notices)).toEqual([STRINGS.moveAllowed]);
  await after(notices, snapshotAt("I1", { state: "suspended" }));
  expect(await after(notices, snapshotAt("I1"))).toEqual([
    STRINGS.moveAllowed,
    STRINGS.resumed,
  ]);
});

/** player/shell#First question of a linear part */
test("the candidate is told that they cannot come back to a question, in both languages", async () => {
  const notices = await placed();
  expect(told(notices)).toEqual([]);
  notices.oneWay = true;
  await notices.updateComplete;
  expect(told(notices)).toEqual([
    "Once you go on from a question, you cannot come back to it.",
  ]);
  notices.locale = INDONESIAN;
  await notices.updateComplete;
  expect(told(notices)).toEqual([
    "Setelah lanjut dari sebuah soal, Anda tidak bisa kembali ke soal itu.",
  ]);
});

/** player/shell#Two answers that could not be sent */
test("each question with an answer that could not be sent is named, by its number or else by its title", async () => {
  const unsentItems = ["I2", "I3"] as ItemKey[];
  const item = {
    item: "I1" as ItemKey,
    number: 1,
    moves: movesWith({ titles: { I3: "About you" } }),
  } as ItemView;
  const notices = await placed(snapshotAt("I1", { item, unsentItems }));
  expect(told(notices)).toEqual([
    "Your last answer to question 2 could not be sent. Give it again before you go on.",
    "Your last answer to “About you” could not be sent. Give it again before you go on.",
  ]);
  notices.locale = INDONESIAN;
  await notices.updateComplete;
  expect(told(notices)).toEqual([
    "Jawaban terakhir Anda untuk soal 2 tidak bisa dikirim. Jawab sekali lagi sebelum melanjutkan.",
    "Jawaban terakhir Anda untuk “About you” tidak bisa dikirim. Jawab sekali lagi sebelum melanjutkan.",
  ]);
});

test("an answer refused to a question of a second part is told by its number", async () => {
  const second: Partial<Snapshot> = {
    item: {
      item: "I2" as ItemKey,
      number: 12,
      moves: movesWith({ first_number: 11 }),
    } as ItemView,
  };
  const notices = await placed(snapshotAt("I2", second));
  expect(
    await after(
      notices,
      snapshotAt("I2", {
        ...second,
        refusals: [refusalOf("I1", "item_not_open")],
      }),
    ),
  ).toEqual([STRINGS.unsaved.closed({ first: 11, last: 11 })]);
});

test("an answer refused to an item of several questions is told by their numbers", async () => {
  const second: Partial<Snapshot> = {
    item: {
      item: "I2" as ItemKey,
      number: 11,
      moves: movesWith({ questions: { I1: { count: 10, answered: 3 } } }),
    } as ItemView,
  };
  const notices = await placed(snapshotAt("I2", second));
  expect(
    await after(
      notices,
      snapshotAt("I2", {
        ...second,
        refusals: [refusalOf("I1", "item_not_open")],
      }),
    ),
  ).toEqual([expect.stringContaining("questions 1 to 10")]);
});

test("an answer refused to a question of a linear part is asked for again by its number, and no more once it is left, and one of a question the page never showed is told as that of an earlier question", async () => {
  const linear = (item: string, number: number): Partial<Snapshot> => ({
    item: {
      item: item as ItemKey,
      number,
      moves: movesWith({ items: [] }),
    } as ItemView,
  });
  const notices = await placed(snapshotAt("I1", linear("I1", 5)));
  const refusals = [refusalOf("I1", "invalid_request")];
  expect(
    await after(
      notices,
      snapshotAt("I1", {
        ...linear("I1", 5),
        refusals,
        refusedItems: ["I1" as ItemKey],
        saves: { ["RESPONSE" as ResponseId]: "refused" },
      }),
    ),
  ).toEqual(["Your last change to question 5 was not saved. Give it again."]);
  const moved = snapshotAt("I2", { ...linear("I2", 6), refusals });
  expect(await after(notices, moved)).toEqual([
    "Your last change to question 5 was not saved, because the question had already closed. What was saved before is kept.",
  ]);
  const reloaded = await placed(snapshotAt("I2", linear("I2", 6)));
  expect(await after(reloaded, moved)).toEqual([
    "Your last change to an earlier question was not saved, because the question had already closed. What was saved before is kept.",
  ]);
});

test.each([
  ["comment", false],
  ["commentElsewhere", true],
] as const)(
  "a comment not saved is told by the number of its question, with the string %s",
  async (string, isElsewhere) => {
    const notices = await placed();
    notices.lostComments = [{ item: "I1" as ItemKey, isElsewhere }];
    notices.locale = INDONESIAN;
    await notices.updateComplete;
    expect(told(notices)).toEqual([
      INDONESIAN.strings.notices.unsaved[string]({ first: 1, last: 1 }),
    ]);
  },
);

test("an answer not given before its question closed is told by the number of that question", async () => {
  const notices = await placed();
  notices.lostAnswers = ["I1" as ItemKey];
  await notices.updateComplete;
  expect(told(notices)).toEqual([
    ENGLISH.strings.notices.unsaved.closed({ first: 1, last: 1 }),
  ]);
});
