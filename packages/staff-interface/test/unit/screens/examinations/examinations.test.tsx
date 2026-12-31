import type { ListedExamination } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { Examinations } from "../../../../src/screens/examinations/list.tsx";
import {
  answerRequests,
  drawn,
  refuseRequests,
  showScreen,
} from "../../../support.tsx";

const WORDS = EXAMINATIONS.examinations;

/** An examination that is open, in which `waiting` candidates wait. */
function running(id: string, opens: string, waiting: number) {
  return {
    id,
    title: id,
    state: "published",
    opens_at: opens,
    closes_at: "2099-01-01T10:00:00Z",
    entries_waiting: waiting,
    admitted_by: "invigilator",
  } satisfies Partial<ListedExamination>;
}

/** platform/staff-interface/examinations#One filled button of the list */
test("the list fills the button of the first examination someone waits in, and otherwise the creation of one", async () => {
  let waiting = 1;
  answerRequests((path) => ({
    data: path.includes("state=published")
      ? [
          running("later", "2026-01-02T08:00:00Z", waiting),
          running("first", "2026-01-01T08:00:00Z", waiting),
        ]
      : [],
  }));
  const list = (
    <Examinations scopes={["examinations:write", "invigilation:read"]} />
  );
  const { host, show } = showScreen(list);
  const filled = () =>
    [...host.querySelectorAll<HTMLElement>('[data-variant="primary"]')].map(
      (button) => button.ariaLabel ?? button.firstChild?.textContent,
    );
  await expect
    .poll(filled)
    .toEqual([WORDS.ofExamination(WORDS.openInvigilation, "first")]);
  waiting = 0;
  show(null);
  show(list);
  await expect.poll(filled).toEqual([WORDS.create]);
});

test("whoever may only read examinations is led to none that somebody else finishes or shares", async () => {
  answerRequests((path) => ({
    data: (["draft", "published"] as const)
      .filter((state) => path.includes(`state=${state}`))
      .map((state) => ({
        ...running(state, "2999-01-01T08:00:00Z", 0),
        state,
      })),
  }));
  const { host } = showScreen(
    <Examinations scopes={["examinations:read", "results:read"]} />,
  );
  await expect.poll(() => host.textContent).toContain("published");
  expect(host.textContent).toContain("draft");
  expect(host.textContent).not.toContain(WORDS.finish);
  expect(host.textContent).not.toContain(WORDS.shareCodes);
});

/**
 * platform/staff-interface/examinations#Practice test open for months in the list
 * platform/staff-interface/examinations#Practice test published while it is open
 * platform/staff-interface/examinations#Examination published for now
 */
test.for([
  {
    entered: true,
    may: "share codes",
    leads: [WORDS.openInvigilation, WORDS.results],
  },
  {
    entered: false,
    may: "share codes",
    leads: [WORDS.shareCodes, WORDS.shareCodes],
  },
  {
    entered: false,
    may: "read results",
    leads: [WORDS.openInvigilation, WORDS.results],
  },
] as const)(
  "an open examination whose candidates enter alone stands after one with an invigilator, and whoever may $may is led to $leads where someone has entered: $entered",
  async ({ entered, may, leads: [ofInvigilated, ofAlone] }) => {
    answerRequests((path) => ({
      data: path.includes("state=published")
        ? [
            {
              ...running("practice", "2026-01-01T08:00:00Z", 0),
              admitted_by: "automatic",
              codes_used: entered,
            },
            {
              ...running("in a room", "2026-01-02T08:00:00Z", 0),
              codes_used: entered,
            },
          ]
        : [],
    }));
    const { host } = showScreen(
      <Examinations
        scopes={[
          "invigilation:read",
          "results:read",
          ...(may === "share codes" ? (["entries:write"] as const) : []),
        ]}
      />,
    );
    const links = () =>
      [...host.querySelectorAll("li .provatia-button, li a[aria-label]")].map(
        (link) => link.ariaLabel,
      );
    await expect
      .poll(() => [...new Set(links())])
      .toEqual([
        WORDS.ofExamination(ofInvigilated, "in a room"),
        WORDS.ofExamination(ofAlone, "practice"),
      ]);
  },
);

/** platform/staff-interface/examinations#Key in doubt in a practice test */
test("an open examination that nobody waits in leads to its keys in doubt, before one that needs nobody", async () => {
  const practice = (id: string, keys: number) => ({
    ...running(id, "2026-01-01T08:00:00Z", 0),
    admitted_by: "automatic",
    codes_used: true,
    keys_in_doubt: keys,
  });
  answerRequests((path) => ({
    data: path.includes("state=published")
      ? [practice("sound", 0), practice("doubtful", 2)]
      : [],
  }));
  const { host } = showScreen(<Examinations scopes={["results:read"]} />);
  const rows = () =>
    [...host.querySelectorAll("li")].map((row) => [
      row.querySelector("a[aria-label]")?.ariaLabel,
      row.textContent.includes(WORDS.keysInDoubt(2)),
    ]);
  await expect.poll(rows).toEqual([
    [WORDS.ofExamination(WORDS.checkKeys, "doubtful"), true],
    [WORDS.ofExamination(WORDS.results, "sound"), false],
  ]);
});

/** platform/staff-interface/examinations#Key in doubt while an invigilator admits */
test("an open examination with an invigilator leads to the invigilation while a key of it is in doubt", async () => {
  answerRequests((path) => ({
    data: path.includes("state=published")
      ? [
          {
            ...running("in a room", "2026-01-01T08:00:00Z", 0),
            codes_used: true,
            keys_in_doubt: 1,
          },
        ]
      : [],
  }));
  const { host } = showScreen(
    <Examinations scopes={["results:read", "invigilation:read"]} />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.keysInDoubt(1));
  expect(host.querySelector("li .provatia-button")?.ariaLabel).toBe(
    WORDS.ofExamination(WORDS.openInvigilation, "in a room"),
  );
});

/** platform/staff-interface/loading#List of examinations that is not read */
test("a list that is not read is not said to need nobody, and its refusal is said once", async () => {
  refuseRequests((path) => !path.includes("state=draft"));
  const { host } = showScreen(<Examinations scopes={["examinations:write"]} />);
  const refused = ENGLISH.problems.temporarily_unavailable;

  await expect.poll(() => host.textContent).toContain(refused);
  await drawn();

  expect(host.textContent.split(refused)).toHaveLength(2);
  expect(host.textContent).not.toContain(WORDS.nothingNow);
  expect(host.textContent).not.toContain(WORDS.none);
});

/** platform/staff-interface/loading#Connection lost while a screen follows */
test("a connection lost while the list is shown is said once, over the examinations read last", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  answerRequests((path) => ({
    data: path.includes("awaiting=false")
      ? [
          {
            ...running("Planets", "2026-01-01T08:00:00Z", 0),
            state: "closed",
          },
        ]
      : [],
  }));
  const { host } = showScreen(<Examinations scopes={["examinations:write"]} />);
  await expect.poll(() => host.textContent).toContain("Planets");

  refuseRequests(() => true);
  await vi.advanceTimersByTimeAsync(60_000);
  const refusals = () => host.querySelectorAll("[role=alert]").length;
  await expect.poll(refusals).toBeGreaterThan(0);
  await drawn();

  expect(refusals()).toBe(1);
  expect(host.textContent).toContain("Planets");
});

/** platform/staff-interface/examinations#Examinations of a new organisation */
test("the examinations of an organisation without a test lead an author to a new one, with importing one beside it", async () => {
  answerRequests(() => ({ data: [] }));
  const { host, show } = showScreen(
    <Examinations scopes={["content:write", "examinations:write"]} />,
  );
  const steps = () =>
    [...host.querySelectorAll(".staff-empty a")].map((link) => [
      link.textContent,
      link.getAttribute("href"),
    ]);
  await expect.poll(steps).toEqual([
    [WORDS.makeTest, "/item-bank/new-test"],
    [WORDS.importTest, "/item-bank/import"],
  ]);
  expect(host.textContent).toContain(WORDS.noTest);

  show(null);
  show(<Examinations scopes={["examinations:write"]} />);
  await expect.poll(() => host.textContent).toContain(WORDS.noTestYet);
  expect(steps()).toEqual([]);
});
