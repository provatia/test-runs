/** The way from saved questions to a test, and from a test to an examination. */
import type { ListedContent, Test } from "@provatia/platform-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { navigate } from "../../../../../src/navigation/routing.tsx";
import { NewExamination } from "../../../../../src/screens/examinations/new.tsx";
import { NewAssembly } from "../../../../../src/screens/item-bank/assembly/screens.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../../support.tsx";
import { titledTest } from "../../examinations/support.ts";

const MARS: ListedContent = {
  id: "itm_mars",
  kind: "item",
  qti_identifier: "mars",
  title: "Which planet is red?",
  version: 3,
  created_at: "2026-12-05T09:00:00Z",
};

const VENUS: ListedContent = {
  ...MARS,
  id: "itm_venus",
  title: "Which is nearest?",
};

const PLANETS = titledTest("tst_planets", "Planets");

/** Shows the screen of a new test at `address`, in a page just opened. */
function open(address: string): HTMLElement {
  navigate(address);
  return showScreen(<NewAssembly />).host;
}

/** platform/staff-interface/questions#Question paper of a class test */
test("a new test starts with the questions its address names, in their order, and one half assembled of others stays as it was", async () => {
  let sent: unknown;
  answerRequests((path, body) => {
    if (path === "/v1/tests") {
      sent = JSON.parse(body ?? "");
      return Response.json(PLANETS, { status: 201 });
    }
    // The newest come first.
    return { data: path.includes("ids=") ? [MARS, VENUS] : [] };
  });
  const words = ITEM_BANK.assembly;
  const titleOf = (host: HTMLElement) =>
    host.querySelector<HTMLInputElement>("input[name=title]");
  const address = `/item-bank/assembly?item=${VENUS.id},${MARS.id}`;

  const other = open("/item-bank/assembly");
  await userEvent.fill(titleOf(other) ?? other, "Half assembled");
  const host = open(address);
  await expect.poll(() => host.textContent).toContain(MARS.title);
  expect(titleOf(host)?.value).toBe("");
  await userEvent.fill(titleOf(host) ?? host, "Planets");

  // The browser was killed, and both are there.
  const again = open(address);
  await expect.poll(() => titleOf(again)?.value).toBe("Planets");
  expect(titleOf(open("/item-bank/assembly"))?.value).toBe("Half assembled");

  navigate(address);
  await expect.poll(() => titleOf(again)?.value).toBe("Planets");
  press(buttonOf(again, words.submitNew));
  await expect
    .poll(() => window.location.pathname)
    .toBe("/item-bank/tst_planets");
  expect(sent).toMatchObject({
    title: "Planets",
    parts: [{ sections: [{ items: [{ item: VENUS.id }, { item: MARS.id }] }] }],
  });
});

test("a new examination offers the test its address names", async () => {
  answerRequests((path) =>
    path === `/v1/tests/${PLANETS.id}` ? PLANETS : { data: [] },
  );
  navigate(`/examinations/new?test=${PLANETS.id}`);
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write", "content:read"]}
    />,
  );
  await expect
    .poll(() => host.querySelector(".staff-sentence button")?.textContent)
    .toBe(PLANETS.title);
  press(buttonOf(host, EXAMINATIONS.examinations.submitCreate));
  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.examinations.whomRule);
});

test("whom I choose later stays what is pressed as the groups come before it", async () => {
  const { promise: read, resolve: answer } = Promise.withResolvers<Response>();
  answerRequests((path) =>
    path.startsWith("/v1/groups") ? read : { data: [] },
  );
  navigate("/examinations/new");
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write", "content:read"]}
    />,
  );
  const words = EXAMINATIONS.examinations;
  const blank = buttonOf(host, words.whom);
  await userEvent.click(blank);
  const later = buttonOf(host, words.later);
  later.focus();
  answer(Response.json({ data: [{ id: "grp_year_12", name: "Year 12" }] }));
  await expect.poll(() => host.textContent).toContain("Year 12");
  expect(document.activeElement?.textContent).toBe(words.later);
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => blank.textContent).toBe(words.laterChosen);
});

/** The tests a search finds. */
interface Found {
  readonly data: readonly Test[];
}

/**
 * Opens the choice of the test of a new examination among Biology and
 * Planets, with the focus in its search, which `found` answers: a list and
 * no response, whose body is read once, since a pause in the typing asks
 * twice.
 */
async function searchTests(found: Promise<Found>): Promise<{
  readonly host: HTMLElement;
  readonly blank: HTMLElement;
  readonly field: Element;
}> {
  const biology = { ...PLANETS, id: "tst_biology", title: "Biology" };
  answerRequests((path) =>
    path.startsWith("/v1/tests?")
      ? found
      : { data: path === "/v1/tests" ? [biology, PLANETS] : [] },
  );
  navigate("/examinations/new");
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write", "content:read"]}
    />,
  );
  const blank = buttonOf(host, EXAMINATIONS.examinations.whichTest);
  await userEvent.click(blank);
  await expect.poll(() => buttonOf(host, biology.title)).toBeDefined();
  const field = host.querySelector("input[type=search]") ?? host;
  await userEvent.click(field);
  return { host, blank, field };
}

test("a test typed for is chosen by the keyboard once it is found, and none of the list before it is meanwhile", async () => {
  const { promise: found, resolve: answer } = Promise.withResolvers<Found>();
  const { blank } = await searchTests(found);
  await userEvent.keyboard("Plan{Tab}{Enter}");
  expect(blank.textContent).toBe(EXAMINATIONS.examinations.whichTest);
  answer({ data: [PLANETS] });
  await expect
    .poll(() => document.activeElement?.textContent)
    .toMatch(/^Planets/);
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => blank.textContent).toBe("Planets");
});

test("the focus goes back to the search for a test where none is found, which a screen reader is told", async () => {
  const { promise: found, resolve: answer } = Promise.withResolvers<Found>();
  const { host, field } = await searchTests(found);
  await userEvent.keyboard("Mars{Tab}");
  expect(document.activeElement?.textContent).toMatch(/^Biology/);
  // A status is said when it changes, and not when it comes with its text.
  const statuses = [...host.querySelectorAll(":popover-open [role=status]")];
  answer({ data: [] });
  await expect.poll(() => document.activeElement).toBe(field);
  expect(statuses.map(({ textContent }) => textContent)).toContain(
    EXAMINATIONS.examinations.noSuchTest,
  );
});
