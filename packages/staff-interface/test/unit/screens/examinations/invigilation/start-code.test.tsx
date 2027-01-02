import type {
  ObservationCounts,
  Scope,
  StartCode,
} from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { Invigilation } from "../../../../../src/screens/examinations/invigilation/screen.tsx";
import {
  StartCodePanel,
  useStartCode,
} from "../../../../../src/screens/examinations/invigilation/start-code.tsx";
import {
  answerRequests,
  drawn,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import { EMPTY_ROOM } from "../support.ts";

const WORDS = EXAMINATIONS.invigilation.startCode;

/** The start code of an examination, for a staff member who may release it. */
function Panel(): ReactNode {
  return (
    <StartCodePanel
      id="exm_1"
      read={useStartCode("exm_1", true)}
      mayRelease
      isAwaited={false}
    />
  );
}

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
    const { host } = showScreen(<Panel />);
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
  const { host } = showScreen(<Panel />);
  press(await shownButton(host, WORDS.release));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.releaseRule);
});

/** platform/staff-interface/accessibility#Start code released with the keyboard */
test("whoever releases the start code is at it next, to announce it", async () => {
  let isReleased = false;
  vi.spyOn(window, "fetch").mockImplementation((_, init) => {
    isReleased ||= init?.method === "POST";
    return Promise.resolve(
      isReleased ? codeOf("K7M2XQ") : refused(409, "start_code_not_released"),
    );
  });
  const { host } = showScreen(<Panel />);
  const release = await shownButton(host, WORDS.release);
  release.focus();
  press(release);
  await expect
    .poll(() => document.activeElement?.textContent)
    .toContain("K7M2XQ");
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
  const { host } = showScreen(<Panel />);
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

/** platform/staff-interface/invigilation#Candidates who wait for the start code */
test.each<{
  readonly who: string;
  readonly scopes: readonly Scope[];
  readonly standing: Partial<ObservationCounts>;
  readonly heading: string;
  readonly filled: readonly string[];
}>([
  {
    who: "who may release the start code reads how many wait for it",
    scopes: ["coordination:write"],
    standing: { not_started: 3, still_to_come: 27, absent: 27 },
    heading: WORDS.awaitedBy(3).join(" "),
    filled: [WORDS.release],
  },
  {
    who: "who may not reads that the coordinator has not released it",
    scopes: [],
    standing: { not_started: 3, still_to_come: 27, absent: 27 },
    heading: WORDS.notReleased,
    filled: [],
  },
  {
    who: "who may release it reads who is not here yet, while nobody waits for it",
    scopes: ["coordination:write"],
    standing: { still_to_come: 30, absent: 30 },
    heading: EXAMINATIONS.invigilation.stillToCome(30),
    filled: [],
  },
])("$who", async ({ scopes, standing, heading, filled }) => {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? {
          id: "exm_1",
          title: "Mars",
          state: "published",
          closes_at: "2047-01-17T08:30:00Z",
          rooms: [],
          start_code_minutes: 15,
        }
      : path.endsWith("/start-code")
        ? refused(409, "start_code_not_released")
        : path.includes("/observation/counts")
          ? { ...EMPTY_ROOM, ...standing }
          : { data: [] },
  );
  const { host } = showScreen(
    <Invigilation
      id="exm_1"
      me={{ assignments: [], roles: [], scopes }}
      arePhotosHeld={false}
    />,
  );
  await expect.poll(() => host.querySelector("h1")?.textContent).toBe(heading);
  const primary = host.querySelectorAll('button[data-variant="primary"]');
  expect([...primary].map(({ textContent }) => textContent)).toEqual(filled);
});
