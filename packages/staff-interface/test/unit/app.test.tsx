/** Whose screens the staff interface shows while its tabs share a session. */
import type { Me } from "@provatia/platform-client";
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";

import { request } from "../../src/api/api.ts";
import { App } from "../../src/app.tsx";
import { ENGLISH } from "../../src/locales/english.ts";
import { UNAVAILABLE } from "../../src/locales/unavailable.ts";
import { keep, keptOf } from "../../src/navigation/kept.ts";
import {
  answerRequests,
  drawn,
  otherTab,
  refused,
  showScreen,
  typeAtOnce,
} from "../support.tsx";

// The Indonesian strings do not load, as when the connection is lost.
vi.mock(import("../../src/locales/indonesian.ts"), () => {
  throw new TypeError("Failed to fetch");
});

beforeAll(async () => {
  // The code of the screens arrives here, and no test waits for it.
  await import("../../src/screens/item-bank/question/passage.tsx");
  await import("../../src/screens/examinations/index.tsx");
});

const ANI: Me = {
  id: "stf_ani",
  email_address: "ani@example.org",
  display_name: "Ani Wulandari",
  roles: ["author"],
  scopes: ["content:read", "content:write"],
  locale: "en",
  photos_held: false,
  assignments: [],
};

const BUDI: Me = {
  ...ANI,
  id: "stf_budi",
  email_address: "budi@example.org",
  display_name: "Budi Santoso",
};

/** The name under which the browser keeps whose staff session it holds. */
const HOLDER = "provatia-staff-member";

/** An act of a staff member. */
const ACT = "/v1/examinations/exm_1/publication";

/** Has the browser say that the page is returned to. */
async function returned(): Promise<void> {
  window.dispatchEvent(new Event("focus"));
  await drawn();
}

/**
 * A tab in which Ani has typed the title of a new passage, in a browser that
 * Budi was the last to use.
 */
async function tabOfAni() {
  window.history.replaceState(null, "", "/item-bank/passages/new");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  let holder: Me | undefined = ANI;
  const carriedOut: string[] = [];
  answerRequests((path, _, headers) => {
    const shownTo = headers.get("provatia-staff-member") ?? holder?.id;
    if (holder === undefined || holder.id !== shownTo) {
      return refused(401, "unauthenticated");
    }
    if (path === ACT) {
      carriedOut.push(holder.id);
    }
    return path === "/v1/me" ? holder : { data: [] };
  });
  const { host } = showScreen(<App />, BUDI.id);
  const other = otherTab();
  /** The field of the title, when its screen is seen. */
  const title = () =>
    [...host.querySelectorAll("input")].find(
      (field) => field.lang === "en" && field.checkVisibility(),
    );
  await expect.poll(title).toBeDefined();
  await returned();
  expect(title()).toBeDefined();
  typeAtOnce(title() ?? new HTMLInputElement(), "The oxide");
  await drawn();
  return {
    host,
    /** What the title holds, when its screen is seen. */
    title: () => title()?.value,
    /** Under whose staff session each act was carried out. */
    carriedOut,
    /** Has the browser hold the staff session of `next`, telling no tab. */
    hold: (next: Me) => {
      holder = next;
    },
    /** Has another tab sign Ani out, and `next` in, if anybody. */
    signOutElsewhere: () => {
      holder = undefined;
      for (const name of Object.keys(other)) {
        other.removeItem(name);
      }
    },
    signInElsewhere: (next: Me) => {
      holder = next;
      other.setItem(HOLDER, next.id);
    },
  };
}

/** The first heading that is seen in `host`. */
function headingOf(host: HTMLElement): string | undefined {
  return [...host.querySelectorAll("h1")].find((heading) =>
    heading.checkVisibility(),
  )?.innerText;
}

/** Whether the browser asks before the page is left. */
function isAsking(): boolean {
  const leaving = new Event("beforeunload", { cancelable: true });
  window.dispatchEvent(leaving);
  return leaving.defaultPrevented;
}

/**
 * platform/staff-interface/navigation#Signed out in another tab
 * platform/staff-interface/navigation#Signed in again in another tab
 */
test("a sign-out in another tab hides the screens of this one, which the browser asks before closing, and signing in there again brings them back", async () => {
  const { host, title, signOutElsewhere, signInElsewhere } = await tabOfAni();
  signOutElsewhere();
  await expect.poll(() => headingOf(host)).toBe(ENGLISH.signIn.title);
  expect(title()).toBeUndefined();
  expect(isAsking()).toBe(true);
  await returned();
  expect(title()).toBeUndefined();
  signInElsewhere(ANI);
  await returned();
  await expect.poll(title).toBe("The oxide");
  expect(headingOf(host)).not.toBe(ENGLISH.signIn.title);
});

test("a tab that heard nothing of a sign-out looks as it is returned to", async () => {
  const { host, title } = await tabOfAni();
  // A page hears no event of what it writes itself.
  localStorage.removeItem(HOLDER);
  await drawn();
  expect(title()).toBe("The oxide");
  await returned();
  expect(title()).toBeUndefined();
  expect(headingOf(host)).toBe(ENGLISH.signIn.title);
});

/** platform/staff-interface/navigation#Colleague signed in, in another tab */
test("a tab shows no screen of anybody once a colleague has signed in in another", async () => {
  const { host, title, signInElsewhere } = await tabOfAni();
  signInElsewhere(BUDI);
  await expect.poll(() => headingOf(host)).toBe(ENGLISH.signIn.title);
  await returned();
  expect(title()).toBeUndefined();
  expect(host.innerText).not.toContain("Budi");
  signInElsewhere(ANI);
  await returned();
  await expect.poll(title).toBe("The oxide");
});

/** platform/staff-interface/navigation#Colleague signed in, in another tab */
test("what is pressed on one staff member's screen is not carried out under a colleague's session, and waits there", async () => {
  const { host, title, carriedOut, hold } = await tabOfAni();
  hold(BUDI);
  expect(await request("POST", ACT)).toMatchObject({ ok: false, status: 401 });
  expect(carriedOut).toEqual([]);
  await expect.poll(() => headingOf(host)).toBe(ENGLISH.signIn.title);
  hold(ANI);
  await returned();
  await expect.poll(title).toBe("The oxide");
  await request("POST", ACT);
  expect(carriedOut).toEqual([ANI.id]);
});

/** platform/staff-interface/navigation#Colleague in the same tab */
test.each([
  ["a colleague", BUDI, undefined],
  ["the same staff member", ANI, "Budi"],
])(
  "what was sought in a list is there for whom it was sought by: %s signs in",
  async (_, next, sought) => {
    const { host, hold, signOutElsewhere } = await tabOfAni();
    keep("sought", "Budi");
    signOutElsewhere();
    await expect.poll(() => headingOf(host)).toBe(ENGLISH.signIn.title);
    hold(next);
    const form = [...host.querySelectorAll("form")].find((each) =>
      each.checkVisibility(),
    );
    const enter = (name: string, text: string) => {
      const field = form?.querySelector<HTMLInputElement>(`[name="${name}"]`);
      typeAtOnce(field ?? new HTMLInputElement(), text);
    };
    enter("email_address", next.email_address);
    enter("password", "correct horse battery");
    form?.requestSubmit();
    await expect.poll(() => form?.querySelector("[name=code]")).toBeTruthy();
    enter("code", "123456");
    await expect.poll(() => headingOf(host)).not.toBe(ENGLISH.signIn.title);
    await expect.poll(() => document.activeElement?.tagName).toBe("H1");
    expect(keptOf("sought")).toBe(sought);
  },
);

/** platform/staff-interface/accessibility#Page heard in Firefox */
test("the page states its language before a word of it is drawn", async () => {
  const page = document.documentElement;
  const { lang } = page;
  page.lang = "id";
  answerRequests(() => refused(401, "unauthenticated"));
  /** The language stated, and each heading drawn, in their order. */
  const changes: string[] = [];
  const observer = new MutationObserver((records) => {
    for (const { target, type, addedNodes } of records) {
      if (type === "childList") {
        const isDrawn = [...addedNodes].some(
          (node) => node instanceof Element && node.querySelector("h1"),
        );
        changes.push(...(isDrawn ? ["heading"] : []));
      } else if (target === page) {
        changes.push(page.lang);
      }
    }
  });
  observer.observe(document, {
    subtree: true,
    childList: true,
    attributeFilter: ["lang"],
  });
  onTestFinished(() => {
    observer.disconnect();
    page.lang = lang;
  });
  const { host } = showScreen(<App />);
  await expect.poll(() => headingOf(host)).toBe(ENGLISH.signIn.title);
  await drawn();
  expect(changes).toEqual(["en", "heading"]);
});

/** platform/staff-interface/loading#Language chosen without a connection */
test("strings of a language that do not load are said to be missing, and what was entered is not given up unasked", async () => {
  const { host, title, hold, signOutElsewhere } = await tabOfAni();
  signOutElsewhere();
  await expect.poll(() => headingOf(host)).toBe(ENGLISH.signIn.title);
  hold({ ...ANI, locale: "id" });
  await returned();
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(UNAVAILABLE.id.unavailable);
  expect(document.documentElement.lang).toBe("id");
  expect(title()).toBeUndefined();
  expect(isAsking()).toBe(true);
});

/** platform/staff-interface/navigation#Path in the place of an identifier */
test.for([
  "/item-bank/..%2Fusers%2Fme",
  "/item-bank/..%2F..%2Fv1%2Forganization",
  "/examinations/..%2Fcandidates",
])(
  "%s is the address of no page, and nothing is asked for by it",
  async (address) => {
    window.history.replaceState(null, "", address);
    onTestFinished(() => window.history.replaceState(null, "", "/"));
    const requests = answerRequests((path) =>
      path === "/v1/me"
        ? { ...ANI, scopes: [...ANI.scopes, "examinations:read"] }
        : { data: [] },
    );
    const { host } = showScreen(<App />);
    const heading = () => host.querySelector("main h1")?.textContent;
    await expect.poll(heading).toBeDefined();
    await drawn();
    expect(new Set(requests())).toEqual(new Set(["/v1/me"]));
    expect(heading()).toBe(ENGLISH.shell.notFoundTitle);
  },
);

/** platform/staff-interface/navigation#Path in the query of a link */
test("what the query of a link names in the place of an identifier is not asked for", async () => {
  window.history.replaceState(null, "", "/examinations/new?like=../users/me");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const requests = answerRequests((path) =>
    path === "/v1/me"
      ? { ...ANI, scopes: ["examinations:read", "examinations:write"] }
      : { data: [] },
  );
  const { host } = showScreen(<App />);
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.not_found);
  expect(requests()).not.toContain("/v1/users/me");
});
