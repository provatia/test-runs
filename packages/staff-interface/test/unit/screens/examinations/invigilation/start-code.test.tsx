import type { StartCode } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { StartCodePanel } from "../../../../../src/screens/examinations/invigilation/start-code.tsx";
import {
  drawn,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

const WORDS = EXAMINATIONS.invigilation.startCode;

/** The start code `code`, which changes at once. */
function codeOf(code: string): Response {
  return Response.json({
    code,
    changes_at: "2027-01-11T08:05:00Z",
  } satisfies StartCode);
}

/** Answers each request with the next of `answers`, and then the last. */
function answerInTurn(...answers: readonly (() => Response)[]): void {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  let asked = 0;
  vi.spyOn(window, "fetch").mockImplementation(() => {
    const answer = answers[Math.min(asked, answers.length - 1)];
    asked += 1;
    return Promise.resolve(answer?.() ?? Response.error());
  });
  onTestFinished(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });
}

/** platform/staff-interface/invigilation#Code changed while shown */
test.for([
  ["is not answered", () => new Response(null, { status: 503 })],
  ["comes before the change", () => codeOf("AAAAAA")],
] as const)(
  "the start code is replaced though a reading of it as it changes %s",
  async ([, between]) => {
    answerInTurn(
      () => codeOf("AAAAAA"),
      between,
      () => codeOf("BBBBBB"),
    );
    const { host } = showScreen(<StartCodePanel id="exm_1" mayRelease />);
    await expect
      .poll(() => host.querySelector(".staff-start-code")?.textContent)
      .toBe("AAAAAA");
    for (let seconds = 0; seconds < 5; seconds += 1) {
      await vi.advanceTimersByTimeAsync(1000);
      await drawn();
    }
    await expect
      .poll(() => host.querySelector(".staff-start-code")?.textContent)
      .toBe("BBBBBB");
  },
);

test("a start code released too early says from when it can be", async () => {
  vi.spyOn(window, "fetch").mockImplementation((_, init) =>
    Promise.resolve(
      refused(
        409,
        init?.method === "POST"
          ? "start_code_closed"
          : "start_code_not_released",
      ),
    ),
  );
  const { host } = showScreen(<StartCodePanel id="exm_1" mayRelease />);
  press(await shownButton(host, WORDS.release));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.releaseRule);
});

test("the release of the start code is offered once the API says that nobody has released it", async () => {
  let answer: (response: Response) => void = () => undefined;
  const fetching = vi.spyOn(window, "fetch").mockImplementation(
    () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  );
  onTestFinished(() => fetching.mockRestore());
  const { host } = showScreen(<StartCodePanel id="exm_1" mayRelease />);
  await drawn();
  expect(host.textContent).not.toContain(WORDS.release);
  answer(
    Response.json(
      { code: "start_code_not_released", detail: "", title: "", status: 409 },
      {
        status: 409,
        headers: { "content-type": "application/problem+json" },
      },
    ),
  );
  await expect.poll(() => host.textContent).toContain(WORDS.release);
});
