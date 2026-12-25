import type { ListedCandidateRecord } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { CandidateSearch } from "../../../src/lists/candidate-search.tsx";
import { ENGLISH as CANDIDATES } from "../../../src/locales/candidates/english.ts";
import { answerRequests, buttonOf, showScreen } from "../../support.tsx";

test("a search asks for nothing before it is typed in and once its typing pauses, and neither typing nor adding a record renders a row found again", async () => {
  const records = Array.from({ length: 100 }, (_, index) => ({
    id: `cnd_${String(index)}`,
    name: `Dian ${String(index)}`,
    reference: `2027-${String(index)}`,
  }));
  const requests = answerRequests(() => ({ data: records }));
  const rendered: string[] = [];
  const added: string[] = [];
  const search = (said: string) => (
    <CandidateSearch
      onAdd={(chosen: readonly ListedCandidateRecord[]) => {
        added.push(...chosen.map(({ name }) => `${said}${name}`));
      }}
    />
  );
  // The name of a row's button is made as the row is rendered.
  const { addMember } = CANDIDATES;
  const naming = vi.spyOn(CANDIDATES, "addMember");
  naming.mockImplementation((name) => {
    rendered.push(name);
    return addMember(name);
  });
  onTestFinished(() => {
    naming.mockRestore();
  });
  const { host, show } = showScreen(search(""));
  const field = host.querySelector("input");
  if (field === null) {
    throw new Error("the search shows no field");
  }
  expect(requests()).toEqual([]);
  // Its pauses are the test's, however long a machine takes for a key.
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  // `userEvent.type` moves a faked clock on while its keys are on their way.
  field.focus();
  await userEvent.keyboard("2027");
  expect(requests()).toEqual([]);
  vi.runOnlyPendingTimers();
  await expect.poll(() => host.querySelectorAll("li").length).toBe(100);
  expect(new Set(rendered).size).toBe(100);
  expect(requests()).toEqual(["/v1/candidate-records?starts_with=2027"]);

  rendered.length = 0;
  await userEvent.keyboard("-");
  expect(rendered).toEqual([]);

  // A button of a row rendered before calls what the search is given now.
  show(search("again: "));
  buttonOf(host, addMember("Dian 7")).click();
  await expect.poll(() => added).toEqual(["again: Dian 7"]);
  expect(rendered).toEqual([]);
});

test("candidates found by an earlier search cannot be added while others are awaited, and are gone once those are refused", async () => {
  const { promise: held, resolve: answer } = Promise.withResolvers<undefined>();
  const found = ["Ani", "Budi"].map((name) => ({
    id: `cnd_${name}`,
    name,
    reference: name,
  }));
  answerRequests((path) =>
    path.endsWith("=2")
      ? { data: found }
      : held.then(() => Response.json({ status: 503 }, { status: 503 })),
  );
  const { host } = showScreen(<CandidateSearch onAdd={() => undefined} />);
  const field = host.querySelector("input") ?? host;
  await userEvent.fill(field, "2");
  await expect.poll(() => host.querySelectorAll("li")).toHaveLength(2);
  await userEvent.fill(field, "27");
  const together = () => buttonOf(host, CANDIDATES.addShown(2));
  await expect.poll(together).toHaveProperty("disabled", true);
  const alone = buttonOf(host, CANDIDATES.addMember("Ani"));
  alone.focus();
  expect(document.activeElement).not.toBe(alone);
  answer(undefined);
  await expect.poll(() => host.querySelectorAll("li")).toHaveLength(0);
});

test("the keyboard adds no candidate of an earlier search as it leaves the field at once", async () => {
  const found = [{ id: "cnd_ani", name: "Ani", reference: "2" }];
  const { promise: held } = Promise.withResolvers<Response>();
  answerRequests((path) => (path.endsWith("=2") ? { data: found } : held));
  const added: string[] = [];
  const { host } = showScreen(
    <CandidateSearch
      onAdd={(chosen) => {
        added.push(...chosen.map(({ name }) => name));
      }}
    />,
  );
  await userEvent.fill(host.querySelector("input") ?? host, "2");
  await expect.poll(() => host.querySelectorAll("li")).toHaveLength(1);
  await userEvent.keyboard("7{Tab}{Enter}");
  expect(added).toEqual([]);
});
