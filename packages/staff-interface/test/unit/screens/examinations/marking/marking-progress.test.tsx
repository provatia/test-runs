/** The questions of an examination that a person marks. */
import type { ItemToMark } from "@provatia/platform-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { Progress } from "../../../../../src/screens/examinations/marking/progress.tsx";
import { FOLLOWED_AFTER_MILLISECONDS } from "../../../../../src/screens/examinations/stage.ts";
import { answerRequests, showScreen } from "../../../../support.tsx";

const WORDS = EXAMINATIONS.marking;

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});

afterEach(() => {
  vi.useRealTimers();
});

/** An essay whose responses are counted as `counted`, and none otherwise. */
function essay(counted: Partial<ItemToMark["responses"]>): ItemToMark {
  return {
    item: "ESSAY",
    title: "Red planet",
    number: 2,
    responses: {
      awaiting_first_mark: 0,
      awaiting_second_mark: 0,
      awaiting_adjudication: 0,
      awaiting_others: 0,
      settled: 0,
      ...counted,
    },
  };
}

test("a marker who comes before the answers is told that they are yet to come, and sees them once they do", async () => {
  let items: readonly ItemToMark[] = [];
  answerRequests(() => ({ title: "Mars", items }));
  const { host } = showScreen(<Progress id="exm_1" readsExaminations />);
  await expect.poll(() => host.textContent).toContain(WORDS.noItems);

  items = [essay({ awaiting_first_mark: 3 })];
  await vi.advanceTimersByTimeAsync(FOLLOWED_AFTER_MILLISECONDS);
  await expect.poll(() => host.textContent).toContain(WORDS.left(3));
  expect(host.textContent).not.toContain(WORDS.noItems);
});

/** platform/staff-interface/examinations#Responses that await another marker */
test("a marker who has marked every response reads that they await another, and is offered none", async () => {
  answerRequests(() => ({
    title: "Mars",
    items: [essay({ awaiting_others: 4 })],
  }));
  const { host } = showScreen(<Progress id="exm_1" readsExaminations />);
  await expect.poll(() => host.textContent).toContain(WORDS.awaitingOthers(4));
  expect(host.textContent).not.toContain(WORDS.allMarked(0));
  expect(host.querySelectorAll("button")).toHaveLength(0);
});

test("a response to decide between two marks is offered, though every other is marked", async () => {
  answerRequests(() => ({
    title: "Mars",
    items: [essay({ awaiting_adjudication: 1, settled: 2 })],
  }));
  const { host } = showScreen(<Progress id="exm_1" readsExaminations />);
  await expect.poll(() => host.textContent).toContain(WORDS.toDecide(1));
  expect(host.querySelectorAll("button")).toHaveLength(1);
});
