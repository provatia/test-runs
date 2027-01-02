import { pressEnterAt } from "@provatia/browser-testing/keys";
import type { ObservedEntry } from "@provatia/platform-client";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { Needs } from "../../../../../src/screens/examinations/invigilation/needs.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  settle,
  showScreen,
} from "../../../../support.tsx";

/** The entry of `name`, waiting since the minute `since` of an hour. */
function waits(name: string, since: number): ObservedEntry {
  return {
    id: name,
    candidate_record: name,
    name,
    reference: name,
    state: "waiting",
    room: null,
    waiting_began_at: `2027-01-11T08:0${String(since)}:00Z`,
  };
}

/** The list of `entries` under what the screen shows above it. */
function List({
  above,
  entries,
  onAdmitAll = () => undefined,
}: {
  readonly above?: string;
  readonly entries: readonly ObservedEntry[];
  readonly onAdmitAll?: (shown: readonly ObservedEntry[]) => void;
}): ReactNode {
  return (
    <>
      {above === undefined ? null : <p>{above}</p>}
      <Needs
        id="exm_1"
        entries={entries}
        left={[]}
        isAdmitting
        isIntervening
        isShowingPhotos={false}
        onServed={() => undefined}
        onAdmitAll={onAdmitAll}
        onAdmitPaused={() => undefined}
      />
    </>
  );
}

/** The button that admits `name`. */
function admitOf(host: HTMLElement, name: string): HTMLElement {
  const words = EXAMINATIONS.invigilation;
  return buttonOf(host, words.forCandidate(words.admit, name, name));
}

/** platform/staff-interface/invigilation#Candidate who comes again */
test("one who was refused and enters the code again is announced again, though they stand there still", () => {
  const { host, show } = showScreen(<List entries={[]} />);
  const said = () => host.querySelector("[role=status]")?.firstChild;
  show(<List entries={[waits("Ani", 1)]} />);
  const first = said();
  expect(first?.textContent).toBe(EXAMINATIONS.invigilation.came("Ani", "Ani"));

  show(<List entries={[]} />);
  expect(said()).toBe(first);
  show(<List entries={[waits("Ani", 2)]} />);

  // A screen reader says what is put there, and not what stays there.
  expect(said()?.textContent).toBe(first?.textContent);
  expect(said()).not.toBe(first);
  expect(admitOf(host, "Ani").isConnected).toBe(true);
});

/** platform/staff-interface/accessibility#Status read after it was said */
test("what was said of somebody who came is gone from the status 10 seconds later", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const { host, show } = showScreen(<List entries={[]} />);
  show(<List entries={[waits("Ani", 1)]} />);
  const said = () => host.querySelector("[role=status]")?.textContent;
  await expect.poll(said).toBe(EXAMINATIONS.invigilation.came("Ani", "Ani"));
  await expect
    .poll(() => {
      vi.advanceTimersByTime(1000);
      return said();
    })
    .toBe("");
  show(<List entries={[waits("Ani", 1), waits("Budi", 2)]} />);
  expect(said()).toBe(EXAMINATIONS.invigilation.came("Budi", "Budi"));
});

/** platform/staff-interface/actions#Notice that moves the rows */
test("a press of a pointer on a row that has just moved is left out, whatever moved it, and a key is always meant", async () => {
  const requests = answerRequests(() => ({}));
  const entries = [waits("Ani", 1), waits("Budi", 2)];
  const { host, show } = showScreen(<List entries={entries} />);

  // A notice comes to stand above the list.
  show(<List above="There is no connection." entries={entries} />);
  press(admitOf(host, "Ani"));
  expect(requests()).toEqual([]);
  // The browser gives a click made by a key no count.
  admitOf(host, "Ani").click();
  await expect
    .poll(requests)
    .toEqual(["/v1/examinations/exm_1/entries/Ani/admission"]);

  settle();
  press(admitOf(host, "Budi"));
  await expect.poll(requests).toHaveLength(2);
});

test("a press of the button under the rows is left out as a row comes to stand there, and then admits those shown", () => {
  answerRequests(() => ({}));
  const admitted: string[][] = [];
  const list = (entries: readonly ObservedEntry[]) => (
    <List
      entries={entries}
      onAdmitAll={(shown) => {
        admitted.push(shown.map(({ id }) => id));
      }}
    />
  );
  const two = [waits("Ani", 1), waits("Budi", 2)];
  const three = [...two, waits("Citra", 3)];
  const { host, show } = showScreen(list(two));
  show(list(three));
  const everyone = () =>
    buttonOf(host, EXAMINATIONS.invigilation.admitEveryone(three.length));
  press(everyone());
  press(admitOf(host, "Citra"));
  expect(admitted).toEqual([]);
  settle();
  press(everyone());
  expect(admitted).toEqual([["Ani", "Budi", "Citra"]]);
});

test("the focus goes to the next one's name after an admission, and stays with who has gone on to type", async () => {
  answerRequests(() => ({}));
  const { host } = showScreen(
    <>
      <input aria-label="Find" />
      <List entries={[waits("Ani", 1), waits("Budi", 2), waits("Citra", 3)]} />
    </>,
  );
  const admit = admitOf(host, "Ani");
  admit.focus();
  admit.click();
  await expect
    .poll(() => document.activeElement)
    .toBe(admitOf(host, "Budi").closest("li")?.querySelector("a"));

  const next = admitOf(host, "Budi");
  next.click();
  const search = host.querySelector("input");
  search?.focus();
  await expect.poll(() => next.isConnected).toBe(false);
  expect(document.activeElement).toBe(search);
});

test("the focus goes to the next one's name too as a colleague serves the one whose button has it", () => {
  const [ani, budi, citra] = [
    waits("Ani", 1),
    waits("Budi", 2),
    waits("Citra", 3),
  ];
  const { host, show } = showScreen(<List entries={[ani, budi, citra]} />);
  admitOf(host, "Budi").focus();
  show(<List entries={[ani, citra]} />);
  expect(document.activeElement?.textContent).toBe("Citra");

  // The last is followed by the first who still waits.
  admitOf(host, "Citra").focus();
  show(<List entries={[ani]} />);
  expect(document.activeElement?.textContent).toBe("Ani");
});

test("the focus goes to the first who is still to be looked at as everyone who waits is admitted, and to the heading where nobody is", () => {
  const second = {
    ...waits("Citra", 3),
    attempt: { id: "att_citra", state: "in_progress" },
  } as ObservedEntry;
  const waiting = [waits("Ani", 1), waits("Budi", 2)];
  const { host, show } = showScreen(null);
  const room = (entries: readonly ObservedEntry[]) => {
    show(
      <main>
        <h1 tabIndex={-1}>Lab 2</h1>
        <List entries={entries} />
      </main>,
    );
  };
  const admitEveryone = () => {
    settle();
    const everyone = buttonOf(
      host,
      EXAMINATIONS.invigilation.admitEveryone(waiting.length),
    );
    everyone.focus();
    everyone.click();
  };
  room([...waiting, second]);
  admitEveryone();
  room([second]);
  expect(document.activeElement?.textContent).toBe("Citra");

  room(waiting);
  admitEveryone();
  room([]);
  expect(document.activeElement?.textContent).toBe("Lab 2");
});

/** platform/staff-interface/invigilation#Action whose answer is lost */
test("an admission whose answer was lost is not said to have failed once the candidate is admitted", async () => {
  answerRequests(() => Promise.reject(new TypeError("Failed to fetch")));
  const { host, show } = showScreen(<List entries={[waits("Ani", 1)]} />);
  const refusal = () => host.querySelector("[role=alert]");
  press(admitOf(host, "Ani"));
  await expect.poll(refusal).not.toBeNull();

  show(<List entries={[]} />);
  expect(host.textContent).toContain("Ani");
  expect(refusal()).toBeNull();
});

/** platform/staff-interface/actions#Enter pressed once more as the focus moves on */
test("Enter pressed again as the focus comes to the next one's name does nothing, and pressed later opens their page", async () => {
  answerRequests(() => ({}));
  const { host } = showScreen(
    <List entries={[waits("Ani", 1), waits("Budi", 2)]} />,
  );
  const { pathname } = window.location;
  const start = performance.now();
  admitOf(host, "Ani").focus();
  pressEnterAt(start);
  await expect.poll(() => document.activeElement?.textContent).toBe("Budi");

  pressEnterAt(start + DOUBLE_CLICK_MILLISECONDS);
  expect(window.location.pathname).toBe(pathname);
  pressEnterAt(performance.now() + DOUBLE_CLICK_MILLISECONDS + 1);
  expect(window.location.pathname).toBe(
    "/examinations/exm_1/invigilation/Budi",
  );
});
