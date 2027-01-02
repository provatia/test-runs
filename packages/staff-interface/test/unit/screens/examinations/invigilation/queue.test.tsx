import type { ObservedEntry } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import {
  type Queue,
  useQueue,
} from "../../../../../src/screens/examinations/invigilation/queue.ts";
import { showScreen } from "../../../../support.tsx";

/** An entry that writes, which the tests make others of. */
const ENTRY: ObservedEntry = {
  id: "",
  candidate_record: "",
  state: "admitted",
  room: null,
};

/** The entry of `name`, waiting since the minute `since` of an hour. */
function waits(name: string, since: number): ObservedEntry {
  return {
    ...ENTRY,
    id: name,
    state: "waiting",
    waiting_began_at: `2027-01-11T08:${String(since).padStart(2, "0")}:00Z`,
  };
}

/** The entry of `name`, admitted. */
function admitted(name: string): ObservedEntry {
  return { ...ENTRY, id: name };
}

/** A queue of those it is given, who need the invigilator, and what it holds. */
function queueOf(entries: readonly ObservedEntry[]) {
  const held: { queue?: Queue } = {};
  function Holder({
    given,
  }: {
    readonly given: readonly ObservedEntry[];
  }): ReactNode {
    held.queue = useQueue(given);
    return null;
  }
  const { show } = showScreen(<Holder given={entries} />);
  return {
    names: () => held.queue?.starting.map(({ id }) => id),
    looked: () => held.queue?.looked.map(({ id }) => id),
    came: () => held.queue?.came.entries.map(({ id }) => id),
    served: () => [...(held.queue?.served ?? [])],
    touch: () => held.queue?.onTouch(),
    observe: (given: readonly ObservedEntry[]) => {
      show(<Holder given={given} />);
    },
  };
}

test("who has waited longest stands first, and who comes later last", () => {
  const queue = queueOf([waits("Budi", 4), waits("Ani", 2)]);
  expect(queue.names()).toEqual(["Ani", "Budi"]);
  expect(queue.came()).toEqual([]);
  queue.observe([waits("Citra", 1), waits("Budi", 4), waits("Ani", 2)]);
  expect(queue.names()).toEqual(["Ani", "Budi", "Citra"]);
  expect(queue.came()).toEqual(["Citra"]);
});

test("one who moves to another computer, or is paused, stands apart from those who wait to start, also once they are served", () => {
  const attempt = {
    id: "att_1",
    state: "in_progress",
    remaining_times: [],
    break_held: false,
    cut_short: false,
    items_presented: 1,
    items_responded: 0,
  } as const;
  const moving = { ...waits("Citra", 3), attempt };
  const paused = {
    ...admitted("Dimas"),
    attempt: { ...attempt, state: "suspended" },
  } as const;
  const queue = queueOf([waits("Ani", 1), moving, paused]);
  expect(queue.names()).toEqual(["Ani"]);
  expect(queue.looked()).toEqual(["Dimas", "Citra"]);

  // Ani is admitted, and needs nobody from now on.
  queue.observe([moving, paused]);
  expect(queue.names()).toEqual(["Ani"]);
  expect(queue.looked()).toEqual(["Dimas", "Citra"]);
  expect(queue.served()).toEqual(["Ani"]);
});

test("one who is in both lists read, since they changed between the two, stands once", () => {
  const attempt = {
    id: "att_1",
    state: "suspended",
    remaining_times: [],
    break_held: false,
    cut_short: false,
    items_presented: 1,
    items_responded: 0,
  } as const;
  const queue = queueOf([]);
  queue.observe([
    { ...admitted("Dimas"), attempt },
    { ...waits("Dimas", 3), attempt },
  ]);
  expect(queue.looked()).toEqual(["Dimas"]);
});

test("one who is served keeps their place until the list is left alone", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const queue = queueOf([waits("Ani", 1), waits("Budi", 2)]);
  queue.touch();
  queue.observe([waits("Budi", 2)]);
  expect(queue.names()).toEqual(["Ani", "Budi"]);
  await vi.advanceTimersByTimeAsync(3000);
  queue.touch();
  await vi.advanceTimersByTimeAsync(3000);
  expect(queue.names()).toEqual(["Ani", "Budi"]);

  await vi.advanceTimersByTimeAsync(1400);
  await expect.poll(queue.names).toEqual(["Budi"]);
});
