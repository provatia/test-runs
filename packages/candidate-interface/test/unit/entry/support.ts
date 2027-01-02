/** What the tests of the flow share: entries, answers, and a tab. */
import type {
  Answer,
  AttemptAccess,
  CandidateEntry,
  CandidateResults,
  Choice,
  EndedEntryToken,
  Entered,
  ProblemCode,
  ReportDocumentRequest,
} from "@provatia/platform-client";
import type { AttemptLeft, PositionChange } from "@provatia/player";
import { afterEach, beforeEach, expect, onTestFinished, vi } from "vitest";

import * as enteredFlow from "../../../src/entry/accepted-code/flow.ts";
import * as endpoints from "../../../src/entry/api.ts";
import { enter, retry, start, wayOf } from "../../../src/entry/flow.ts";
import type { View } from "../../../src/entry/views.ts";
import { REFUSED, WAITING } from "../../entry.ts";

export { REFUSED, WAITING };

/** The key under which the tab keeps the entry token. */
const KEY = "provatia-entry-token";

export const ADMITTED: CandidateEntry = { ...WAITING, state: "admitted" };
export const TAKING: CandidateEntry = { ...ADMITTED, attempt_open: true };
export const COMPLETED: CandidateEntry = { ...WAITING, state: "completed" };
export const CLOSED: CandidateEntry = {
  ...COMPLETED,
  examination_state: "closed",
};

/** The entry page as the candidate first finds it. */
export const ASKING = {
  page: "entry",
  refusal: undefined,
} as const;

/** The entry page once the entry token is not known any more. */
export const UNKNOWN_TOKEN = {
  ...ASKING,
  refusal: { reason: "unknownToken" },
} as const;

/** What an entry token reads that another browser's replaced. */
export const REPLACED: EndedEntryToken = { ...REFUSED, ended: "replaced" };

/** Where an entry was moved to, as its entry token says once it has ended. */
export const MOVED_TO = {
  title: "TKA susulan",
  opens_at: "2027-04-02T00:30:00Z",
} as const;

/** The entry page while an access code is checked. */
export const CHECKING = { ...ASKING, entering: "7K3M9QX2T4HW" };

/** What the player takes an attempt with. */
export const ACCESS: AttemptAccess = {
  kernel_url: "http://127.0.0.1:8080/",
  attempt: "att_1",
  candidate_session_token: "cst_1",
};

/** The results of one attempt, which its candidate may review. */
export const RESULTS: CandidateResults = {
  reviewable: true,
  solutions_readable: false,
  attempts_left: 0,
  rank_to_come: false,
  results: [
    {
      attempt: "att_1",
      examination_title: "Mars, second sitting",
      completed_at: "2027-01-11T09:41:07Z",
      status: "final",
      cut_short: false,
      terminated: false,
      outcomes: [
        {
          identifier: "SCORE",
          value: { base: { float: 32 } },
          maximum: 40,
        },
      ],
    },
  ],
};

/** The result of `RESULTS`. */
export const [RESULT] = RESULTS.results as [
  CandidateResults["results"][number],
];

/** The page of those results. */
export const RELEASED = {
  page: "result",
  name: "Ani Wulandari",
  read: RESULTS,
  unopened: undefined,
} as const;

/** An answer that carries out a request. */
export function ok<Value>(value: Value): Answer<Value> {
  return { ok: true, value };
}

/** The problem of a refusal. */
type Problem = NonNullable<(Answer<never> & { readonly ok: false })["problem"]>;

/**
 * An answer that refuses a request, or 0 for one that never came, whose
 * problem holds `more` too.
 */
export function refused(
  status: number,
  code?: ProblemCode,
  more: Partial<Problem> = {},
): Answer<never> {
  return {
    ok: false,
    status,
    problem:
      code === undefined
        ? undefined
        : {
            type: "about:blank",
            title: "Refused",
            status,
            code,
            detail: "refused",
            ...more,
          },
  };
}

/** Never answers: a waiting request that stays open. */
export function unanswered(): Promise<never> {
  return new Promise(() => undefined);
}

/** An assessment platform whose endpoints each test answers for. */
export function platform() {
  const answering = vi.mockObject({ ...endpoints });
  for (const endpoint of Object.values(answering)) {
    endpoint.mockImplementation(unanswered);
  }
  return answering;
}

/** A tab that holds `entryToken`, if given, with its flow and its views. */
export function tab(entryToken?: string) {
  const held = new Map<string, string>(
    entryToken === undefined ? [] : [[KEY, entryToken]],
  );
  const answering = platform();
  const loadPlayer = vi.fn(() => Promise.resolve(true));
  const leaveAttempt = vi.fn<() => Promise<AttemptLeft | undefined>>(() =>
    Promise.resolve(undefined),
  );
  const loadEntered = vi.fn<() => Promise<typeof enteredFlow | undefined>>(() =>
    Promise.resolve(enteredFlow),
  );
  // That of a page which is shown.
  const schedule = vi.fn((milliseconds: number, due: () => void) => {
    const timer = setTimeout(due, milliseconds);
    return () => clearTimeout(timer);
  });
  const views: View[] = [];
  const languages: (readonly string[])[] = [];
  const way = wayOf({
    endpoints: answering,
    loadPlayer,
    loadEntered,
    schedule,
    storage: {
      getItem: (key) => held.get(key) ?? null,
      setItem: (key, value) => {
        held.set(key, value);
      },
      removeItem: (key) => {
        held.delete(key);
      },
    },
    show: (view, asked) => {
      views.push(view);
      languages.push(asked);
    },
  });
  way.leaveAttempt = leaveAttempt;
  const { choose, complete, downloadReport, retake, review } = enteredFlow;
  // What the controls of the pages and the page itself do.
  const flow = {
    ask: () => enteredFlow.goBack(way),
    choose: (chosen: Choice) => choose(way, chosen),
    complete: (change: PositionChange, allSaved: boolean) =>
      complete(way, change, allSaved),
    downloadReport: (number: string, printed: ReportDocumentRequest) =>
      downloadReport(way, number, printed),
    press: () => {
      way.hasActed = true;
    },
    enter: (typed: string) => enter(way, typed),
    retake: () => retake(way),
    retry: () => retry(way),
    review: (attempt: string) => review(way, attempt),
    showResults: () => enteredFlow.showResults(way),
    start: (typed?: string) => start(way, typed),
    startAttempt: (startCode?: string) =>
      enteredFlow.startAttempt(way, startCode),
    stop: () => way.operation.abort(),
  };
  return {
    flow,
    endpoints: answering,
    loadPlayer,
    leaveAttempt,
    loadEntered,
    schedule,
    views,
    languages,
    page: () => views.at(-1)?.page,
    token: () => held.get(KEY),
  };
}

/**
 * Has the connection take each request of the test and answer none; returns
 * the paths of those sent.
 */
export function swallowRequests(): readonly string[] {
  const sent: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((path: string, { signal }: RequestInit) => {
      sent.push(path);
      return new Promise((_, reject) => {
        signal?.addEventListener("abort", () => reject(signal.reason as Error));
      });
    }),
  );
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  return sent;
}

/** The answer to an access code whose entry is `entry`. */
export function entered(entry: CandidateEntry): Answer<Entered> {
  return ok({ entry_token: "ent_secret", candidate_entry: entry });
}

/** Lets every answer that has come be taken in. */
export function settle(): Promise<unknown> {
  return vi.advanceTimersByTimeAsync(0);
}

/** The start page of `entry`, as it first stands. */
export function startOf(entry: CandidateEntry) {
  return {
    page: "start",
    entry,
    isOffline: false,
    isStarting: false,
    refusal: undefined,
  } as const;
}

/** A tab on the start page of its admitted entry. */
export async function admitted() {
  const held = tab("ent_secret");
  held.endpoints.follow.mockResolvedValueOnce(ok(ADMITTED));
  void held.flow.start();
  await settle();
  expect(held.page()).toBe("start");
  return held;
}

/** A tab whose candidate takes the attempt of `entry`. */
export async function taking(entry = TAKING) {
  const held = tab("ent_secret");
  held.endpoints.follow.mockResolvedValueOnce(ok(entry));
  held.endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  void held.flow.start();
  await settle();
  expect(held.page()).toBe("attempt");
  return held;
}

/** An answer a test gives when it chooses to. */
export function later<Value>() {
  let give: (answer: Answer<Value>) => void = () => undefined;
  const answer = new Promise<Answer<Value>>((resolve) => {
    give = resolve;
  });
  return { answer, give };
}

/** How the attempt of `held` is said to have ended. */
export function endOf(held: { readonly views: readonly View[] }) {
  const view = held.views.at(-1);
  return view?.page === "end" ? [view.end, view.allSaved] : view?.page;
}

/** The end of an attempt its candidate ended, with every answer saved. */
export const ENDED = {
  page: "end",
  end: "ended",
  allSaved: true,
  entry: expect.anything() as unknown,
  endedAt: expect.any(String) as string,
} as const;

/** An entry of an examination that releases results as attempts end. */
export const AT_COMPLETION: CandidateEntry = {
  ...TAKING,
  results_released: "at_completion",
};

/** An entry taking an attempt whose result its candidate may cancel. */
export const CANCELLING: CandidateEntry = {
  ...AT_COMPLETION,
  candidates_may_cancel: true,
};

/** The end page that offers the result of `RESULTS` to keep or cancel. */
export const OFFERED = {
  ...ENDED,
  endedAt: RESULT.completed_at,
  choice: RESULT,
} as const;

/** A tab that shows released results. */
export async function reading() {
  const held = tab();
  held.endpoints.enter.mockResolvedValueOnce(
    entered({ ...CLOSED, results_readable: true }),
  );
  held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await held.flow.enter("7K3M-9QX2-T4HW");
  return held;
}

/** Gives each test of the file a clock that it alone moves. */
export function useFlowTimers(): void {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });
}
