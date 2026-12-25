import { pressEnterAt } from "@provatia/browser-testing/keys";
import type { ObservedEntry } from "@provatia/platform-client";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import type { ReactNode } from "react";
import { expect, test } from "vitest";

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
      />
    </>
  );
}

/** The button that admits `name`. */
function admitOf(host: HTMLElement, name: string): HTMLElement {
  const words = EXAMINATIONS.invigilation;
  return buttonOf(host, words.forCandidate(words.admit, name, name));
}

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
