import type { ReactNode } from "react";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../src/locales/english.ts";
import { Page } from "../../../src/navigation/page.tsx";
import { Link, navigate, usePath } from "../../../src/navigation/routing.tsx";
import { Candidates } from "../../../src/screens/candidates/list.tsx";
import {
  answerRequests,
  buttonOf,
  heldAnswer,
  showScreen,
  typeAtOnce,
} from "../../support.tsx";

/** The candidates, and the page of one, which leads back to them, and on. */
function Screens(): ReactNode {
  const path = usePath();
  return (
    <main key={path}>
      {path === "/candidates" ? (
        <Candidates scopes={["candidates:read"]} arePhotosHeld={false} />
      ) : (
        <Page
          title="A candidate"
          parent={{ to: "/candidates", title: ENGLISH.areas.candidates }}
        >
          <Link to="/candidates/groups">Groups</Link>
        </Page>
      )}
    </main>
  );
}

/** The candidates of a page, each named `name` and a number. */
const named = (name: string) =>
  Array.from({ length: 3 }, (_, index) => ({
    id: `cnd_${name}_${String(index)}`,
    name: `${name} ${String(index)}`,
    reference: `S-${String(index)}`,
    has_pnp_document: false,
  }));

/** The second page of what "Bu" finds, and its answer. */
const SECOND = "/v1/candidate-records?starts_with=Bu&cursor=2";
const ON_SECOND = { data: named("Budi") };

/**
 * Seeks "Bu" in the candidates, turns to the second page, and opens its second
 * candidate. `again` is what the second page is answered from then on.
 */
async function openedFromSecondPage(again: () => unknown = () => ON_SECOND) {
  window.history.replaceState(null, "", "/candidates");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  let isOpened = false;
  const asked = answerRequests((path) =>
    path === SECOND
      ? isOpened
        ? again()
        : ON_SECOND
      : {
          data: named(path.includes("starts_with") ? "Bu" : "Ani"),
          next_cursor: "2",
        },
  );
  const { host } = showScreen(<Screens />);
  const link = (name: string) =>
    [...host.querySelectorAll("a")].find((each) => each.textContent === name);
  const field = () => host.querySelector("input");
  await expect.poll(() => link("Ani 0")).toBeDefined();
  typeAtOnce(field() ?? new HTMLInputElement(), "Bu");
  await expect.poll(() => link("Bu 0")).toBeDefined();
  buttonOf(host, ENGLISH.pages.next).click();
  await expect.poll(() => link("Budi 1")).toBeDefined();
  link("Budi 1")?.click();
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe("A candidate");
  isOpened = true;
  const before = asked().length;
  return { host, link, field, askedSince: () => asked().slice(before) };
}

/** What has the focus, by its text. */
const focused = () => document.activeElement?.textContent;

/** platform/staff-interface/navigation#Candidates one after another */
test.each(["the browser's button", "the link of the page"])(
  "%s leads back to the list as it was left: what was sought, its page, and the candidate opened",
  async (way) => {
    const { host, field, askedSince } = await openedFromSecondPage();
    if (way === "the browser's button") {
      window.history.back();
    } else {
      host.querySelector("a")?.click();
    }
    await expect.poll(focused).toBe("Budi 1");
    expect(field()?.value).toBe("Bu");
    expect(host.textContent).toContain(ENGLISH.pages.number(2));
    expect(askedSince()).toEqual([SECOND]);
    window.history.forward();
    await expect.poll(focused).toBe("A candidate");
  },
);

/** platform/staff-interface/navigation#Candidate that is gone */
test("where the candidate opened is gone, the heading has the focus, and keeps it as they come again", async () => {
  let isGone = true;
  const { host, link } = await openedFromSecondPage(() =>
    isGone ? { data: named("Budi").toSpliced(1, 1) } : ON_SECOND,
  );
  window.history.back();
  await expect.poll(() => link("Budi 2")).toBeDefined();
  expect(focused()).toBe(ENGLISH.areas.candidates);
  isGone = false;
  buttonOf(host, ENGLISH.pages.previous).dispatchEvent(
    new PointerEvent("pointerdown", { bubbles: true }),
  );
  buttonOf(host, ENGLISH.pages.previous).click();
  await expect.poll(() => link("Bu 0")).toBeDefined();
  buttonOf(host, ENGLISH.pages.next).click();
  await expect.poll(() => link("Budi 1")).toBeDefined();
  expect(focused()).toBe(ENGLISH.areas.candidates);
});

test("the focus that a staff member has moved before the list is read stays", async () => {
  const held = heldAnswer();
  const { link } = await openedFromSecondPage(() => held.answer);
  window.history.back();
  await expect.poll(focused).toBe(ENGLISH.areas.candidates);
  await userEvent.tab();
  const { activeElement: moved } = document;
  expect(moved?.localName).toBe("a");
  await held.give(ON_SECOND);
  await expect.poll(() => link("Budi 1")).toBeDefined();
  expect(document.activeElement).toBe(moved);
});

test("a link shown at once with its page has the focus again, and not the heading", async () => {
  const { link } = await openedFromSecondPage();
  link("Groups")?.click();
  await expect.poll(() => window.location.pathname).toBe("/candidates/groups");
  expect(focused()).toBe("A candidate");
  window.history.back();
  await expect.poll(focused).toBe("Groups");
});

/** platform/staff-interface/navigation#Candidate opened by its address */
test.each([
  ["its address", undefined],
  ["another page than the list", "/candidates/groups"],
])(
  "the link of a page reached from %s leads where it says, a step on",
  async (_, other) => {
    window.history.replaceState(null, "", other ?? "/candidates/cnd_1");
    onTestFinished(() => window.history.replaceState(null, "", "/"));
    answerRequests(() => ({ data: named("Ani") }));
    const { host } = showScreen(<Screens />);
    if (other !== undefined) {
      navigate("/candidates/cnd_1");
    }
    host.querySelector("a")?.click();
    await expect.poll(() => host.textContent).toContain("Ani 0");
    expect(window.location.pathname).toBe("/candidates");
    window.history.back();
    await expect.poll(() => window.location.pathname).toBe("/candidates/cnd_1");
  },
);

/** platform/staff-interface/navigation#Same sought again */
test("what is sought again is shown from its first page, also after a way back", async () => {
  const { host, link, field } = await openedFromSecondPage();
  window.history.back();
  await expect.poll(() => link("Budi 1")).toBeDefined();
  const seek = async (text: string, found: string) => {
    typeAtOnce(field() ?? new HTMLInputElement(), text);
    await expect.poll(() => link(found)).toBeDefined();
  };
  await seek("", "Ani 0");
  await seek("Bu", "Bu 0");
  expect(host.textContent).not.toContain(ENGLISH.pages.number(2));

  link("Bu 0")?.click();
  await expect.poll(focused).toBe("A candidate");
  window.history.back();
  await expect.poll(focused).toBe("Bu 0");
});

test("any other way to the list shows it from its start", async () => {
  const { link, field, askedSince } = await openedFromSecondPage();
  navigate("/candidates");
  await expect.poll(() => link("Ani 0")).toBeDefined();
  expect(field()?.value).toBe("");
  expect(focused()).toBe(ENGLISH.areas.candidates);
  expect(askedSince()).toEqual(["/v1/candidate-records"]);
});
