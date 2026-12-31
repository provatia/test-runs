/** The questions of an examination that a person marks. */
import type { ItemToMark } from "@provatia/platform-client";
import {
  afterEach,
  beforeEach,
  expect,
  onTestFinished,
  test,
  vi,
} from "vitest";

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
      marked: 0,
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
    items: [essay({ awaiting_adjudication: 1, marked: 2 })],
  }));
  const { host } = showScreen(<Progress id="exm_1" readsExaminations />);
  await expect.poll(() => host.textContent).toContain(WORDS.toDecide(1));
  expect(host.querySelectorAll("button")).toHaveLength(1);
});

/**
 * platform/staff-interface/results#One marker stricter than the other
 * platform/staff-interface/results#Mark that decided between two
 * platform/staff-interface/results#Answers left before one is marked
 */
test("an administrator alone sees the markers of a question beside each other, as they stand while the page is open", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const row = (marker: string, [marks, decided, returned]: number[]) => ({
    marker,
    marks,
    decided,
    returned,
    means: {},
  });
  let compared: object = {
    markers_of_each: 1,
    items: [
      {
        item: "ESSAY",
        title: "Red planet",
        number: 2,
        means: { SCORE: 6 },
        markers: [
          { ...row("operator", [24, 0, 0]), means: { SCORE: 7.0049 } },
          { ...row("stf_budi", [24, 0, 6]), means: { SCORE: 5 } },
          row("stf_citra", [3, 0, 0]),
          row("stf_dedi", [0, 0, 30]),
        ],
      },
    ],
  };
  const answers = (): Record<string, object> => ({
    "/marking-progress": { title: "Mars", items: [essay({ marked: 51 })] },
    "/markers/comparison": compared,
    "/markers": { markers: [] },
  });
  const paths = answerRequests(
    (path) =>
      answers()[path.replace("/v1/examinations/exm_1", "")] ?? { data: [] },
  );
  const { host, show } = showScreen(<Progress id="exm_1" readsExaminations />);
  await expect.poll(() => host.textContent).toContain(WORDS.allMarked(51));
  expect(paths()).toEqual([
    "/v1/examinations/exm_1/marking-progress",
    "/v1/examinations/exm_1/own-marks",
  ]);

  show(<Progress id="exm_1" readsExaminations isAdministrator />);
  const rows = () =>
    [...host.querySelectorAll("section li")].map(
      ({ textContent }) => textContent,
    );
  await expect
    .poll(rows)
    .toEqual([
      "The operator24 marks, mean 7.",
      "A colleague24 marks, mean 5. 6 left to another marker.",
      "A colleague3 marks, too few for a mean.",
      "A colleague30 left to another marker.",
    ]);
  expect(host.textContent).toContain(
    `Mean of all marks: 6${WORDS.compared.ofOthers}`,
  );

  compared = {
    markers_of_each: 2,
    items: [
      {
        item: "ESSAY",
        title: "Red planet",
        means: { SCORE: 6 },
        markers: [row("operator", [1, 2, 0]), row("stf_budi", [0, 1, 0])],
      },
    ],
  };
  await vi.advanceTimersByTimeAsync(FOLLOWED_AFTER_MILLISECONDS);
  await expect
    .poll(rows)
    .toEqual([
      "The operator1 mark, too few for a mean. Decided between two others' marks 2 times.",
      "A colleagueDecided between two others' marks once.",
    ]);
  expect(host.textContent).not.toContain(WORDS.compared.ofOthers);

  compared = {
    markers_of_each: 1,
    items: [
      {
        item: "ESSAY",
        title: "Red planet",
        means: {},
        markers: [row("stf_ani", [0, 0, 1]), row("stf_budi", [0, 0, 1])],
      },
    ],
  };
  await vi.advanceTimersByTimeAsync(FOLLOWED_AFTER_MILLISECONDS);
  const left = "A colleague1 left to another marker.";
  await expect.poll(rows).toEqual([left, left]);
  expect(host.textContent).not.toContain(WORDS.compared.meanOfAll(""));
  expect(host.textContent).not.toContain(WORDS.compared.ofOthers);
});
