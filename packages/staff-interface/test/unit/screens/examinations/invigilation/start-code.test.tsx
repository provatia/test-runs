import type { Scope, StartCode } from "@provatia/platform-client";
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
import { DRAFT } from "../support.ts";

const WORDS = EXAMINATIONS.invigilation.startCode;

/** An examination that is open and asks for a start code. */
const EXAMINATION = {
  ...DRAFT,
  state: "published",
  start_code_minutes: 15,
} as const;

/** The start code of `EXAMINATION`, to a staff member who may release it. */
function StartCodeOf(): ReactNode {
  const code = useStartCode(EXAMINATION);
  return (
    <StartCodePanel id={EXAMINATION.id} code={code} mayRelease isAwaited />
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
    const { host } = showScreen(<StartCodeOf />);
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

/**
 * platform/staff-interface/invigilation#Three who wait for the code
 * platform/staff-interface/invigilation#Code released
 */
test("those who wait for the start code are what the screen is about until it is released, by whoever may", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let code: Partial<StartCode> | undefined;
  answerRequests((path, _, headers) => {
    if (path.endsWith("/start-code")) {
      code = headers.has("idempotency-key")
        ? { code: "K7M2QX", changes_at: "2027-01-11T08:15:00Z" }
        : code;
      return code ?? refused(409, "start_code_not_released");
    }
    return path.includes("/observation/counts")
      ? {
          waiting: 0,
          suspended: 0,
          on_break: 0,
          writing: 0,
          not_started: 3,
          absent: 0,
          refused: 0,
          completed: 0,
          withdrawn: 0,
          examination_suspended: false,
          timed_units: [],
        }
      : path === `/v1/examinations/${EXAMINATION.id}`
        ? { ...EXAMINATION, entries: 3 }
        : { data: [] };
  });
  const [coordinator, invigilator] = [
    ["invigilation:read", "invigilation:write", "coordination:write"] as const,
    ["invigilation:read", "invigilation:write"] as const,
  ].map(
    (scopes: readonly Scope[]) =>
      showScreen(
        <Invigilation
          id={EXAMINATION.id}
          me={{ assignments: [], roles: [], scopes }}
          arePhotosHeld={false}
        />,
      ).host,
  ) as [HTMLElement, HTMLElement];
  const headings = () =>
    [coordinator, invigilator].map(
      (host) => host.querySelector("h1")?.textContent,
    );
  const waiting = WORDS.awaitedBy(3).join(" ");
  await expect.poll(headings).toEqual([waiting, waiting]);
  const filled = (host: HTMLElement) =>
    [...host.querySelectorAll("[data-variant=primary]")].map(
      ({ textContent }) => textContent,
    );
  expect(filled(coordinator)).toEqual([WORDS.release]);
  expect(filled(invigilator)).toEqual([]);
  expect(invigilator.textContent).toContain(WORDS.byCoordinator);
  expect(invigilator.textContent).not.toContain(WORDS.release);

  press(await shownButton(coordinator, WORDS.release));
  await vi.advanceTimersByTimeAsync(5_000);

  const { allIsWell } = EXAMINATIONS.invigilation;
  await expect.poll(headings).toEqual([allIsWell, allIsWell]);
  for (const host of [coordinator, invigilator]) {
    expect(host.querySelector(".staff-start-code")?.textContent).toBe("K7M2QX");
  }
});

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
  const { host } = showScreen(<StartCodeOf />);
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
  const { host } = showScreen(<StartCodeOf />);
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
