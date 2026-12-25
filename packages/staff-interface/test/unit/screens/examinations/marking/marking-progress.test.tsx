/** The questions of an examination that a person marks. */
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

test("a marker who comes before the answers is told that they are yet to come, and sees them once they do", async () => {
  let items: readonly unknown[] = [];
  answerRequests(() => ({ title: "Mars", items }));
  const { host } = showScreen(<Progress id="exm_1" readsExaminations />);
  await expect.poll(() => host.textContent).toContain(WORDS.noItems);

  items = [
    {
      item: "itm_1",
      title: "Red planet",
      number: 2,
      responses: {
        awaiting_first_mark: 3,
        awaiting_second_mark: 0,
        awaiting_adjudication: 0,
        settled: 0,
      },
    },
  ];
  await vi.advanceTimersByTimeAsync(FOLLOWED_AFTER_MILLISECONDS);
  await expect.poll(() => host.textContent).toContain(WORDS.left(3));
  expect(host.textContent).not.toContain(WORDS.noItems);
});
