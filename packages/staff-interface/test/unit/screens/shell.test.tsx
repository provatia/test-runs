import "@provatia/tokens/tokens.css";
import "../../../src/components/components.css";
import "../../../src/staff.css";
import "../../../src/sum.css";

import type { Me } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import {
  beforeAll,
  beforeEach,
  expect,
  onTestFinished,
  test,
  vi,
} from "vitest";
import { page, userEvent } from "vitest/browser";

import { INDONESIAN as ACCOUNT_IN_INDONESIAN } from "../../../src/locales/account/indonesian.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../src/locales/localization.tsx";
import { preloadFirstScreen, Shell } from "../../../src/screens/shell.tsx";
import {
  answerRequests,
  arrived,
  drawn,
  enlargeText,
  press,
  shownButton,
  showScreen,
} from "../../support.tsx";

// The shell loads the code of an area as it is first shown, which the
// browser of the tests transforms first: loaded here, the tests wait for
// the shell's choice of a screen alone.
beforeAll(async () => {
  await import("../../../src/screens/examinations/index.tsx");
});

beforeEach(() => {
  window.history.replaceState(null, "", "/");
});

/** A staff member with `roles` whose roles give `scopes`. */
function member(roles: Me["roles"], scopes: Me["scopes"]): Me {
  return {
    id: "stf_01m92pkxq2ebc9va3d6mefk9v4",
    email_address: "ani@example.org",
    display_name: "Ani Wijaya",
    roles,
    scopes,
    locale: null,
    photos_held: false,
    assignments: [],
  };
}

/** The scopes of an invigilator, who has the examinations and candidates. */
const INVIGILATOR_SCOPES: Me["scopes"] = [
  "candidates:read",
  "candidates:write",
  "examinations:read",
  "examinations:write",
  "entries:write",
  "admission:write",
  "invigilation:read",
  "invigilation:write",
];

/** Shows the shell of `me`, in the element returned. */
function show(me: Me): HTMLElement {
  return showScreen(
    <Shell me={me} onChanged={() => undefined} onSignedOut={() => undefined} />,
  ).host;
}

/** The names of the links of the navigation between areas. */
function navigation(host: HTMLElement): string[] {
  return [...host.querySelectorAll("nav a")].map((link) => link.textContent);
}

/** The heading of what `host` shows. */
function headingOf(host: HTMLElement): string | undefined {
  return host.querySelector("h1")?.textContent;
}

/**
 * platform/staff-interface/accessibility#Focus on a phone
 * platform/staff-interface/accessibility#Areas on two rows at the foot of a phone
 */
test.for(["100%", "130%", "200%"])(
  "with the text at %s, the areas at the foot of a phone cover neither what takes the focus, nor the end of a page, nor a notice",
  async (size) => {
    await page.viewport(320, 640);
    enlargeText(size);
    answerRequests(() => ({ data: [] }));
    const host = show(
      member(
        ["administrator"],
        [...INVIGILATOR_SCOPES, "content:read", "audit:read"],
      ),
    );
    // What comes after the heading moves what stands below it.
    await expect
      .poll(() => host.textContent)
      .toContain("There is no test yet.");
    const controls = Array.from({ length: 40 }, () => {
      const control = document.createElement("button");
      control.className = "provatia-button";
      control.textContent = "Withdraw";
      return control;
    });
    host.querySelector("main")?.append(...controls);
    const edge = (selector: string, side: "top" | "bottom") =>
      host.querySelector(selector)?.getBoundingClientRect()[side] ?? NaN;

    controls[0]?.focus();
    for (const control of controls.slice(1)) {
      await userEvent.tab();
      expect(document.activeElement).toBe(control);
      expect(control.getBoundingClientRect().bottom).toBeLessThanOrEqual(
        edge("nav", "top"),
      );
    }
    window.scrollTo(0, document.documentElement.scrollHeight);
    expect(edge("footer", "bottom")).toBeLessThanOrEqual(edge("nav", "top"));
    expect(edge(".staff-toast", "bottom")).toBeLessThanOrEqual(
      edge("nav", "top"),
    );
    expect(edge("nav", "bottom")).toBe(window.innerHeight);
  },
);

/** platform/staff-interface/accessibility#Areas on two rows at the foot of a phone */
test("what stays in view of a page goes under the areas at the foot of a phone", async () => {
  await page.viewport(320, 640);
  answerRequests(() => ({ data: [] }));
  const host = show(member(["administrator"], INVIGILATOR_SCOPES));
  await expect.poll(() => headingOf(host)).toBeDefined();
  await arrived();
  const sum = document.createElement("div");
  sum.className = "staff-sum";
  sum.style.marginBlock = "40rem";
  sum.textContent = "Nothing is stored yet.";
  host.querySelector("main")?.append(sum);
  sum.scrollIntoView({ block: "end" });
  const { top, height } = sum.getBoundingClientRect();
  const { top: edge } =
    host.querySelector("nav")?.getBoundingClientRect() ?? new DOMRect(NaN);
  window.scrollBy(0, top - edge);
  expect(sum.getBoundingClientRect().top).toBeCloseTo(edge, 0);
  expect(
    document.elementFromPoint(160, edge + height / 2)?.closest("nav"),
  ).not.toBeNull();
});

/** platform/staff-interface/navigation#Marker signed in */
test("a marker is shown the marking, and no navigation, since it is all there is", async () => {
  const requests = answerRequests(() => ({ data: [] }));
  const host = show(member(["marker"], ["marks:write"]));
  await expect.poll(() => headingOf(host)).toBe("Marking");
  expect(host.querySelector("nav")).toBeNull();
  expect(
    [...host.querySelectorAll("a")].map((link) => link.getAttribute("href")),
  ).toEqual(["/", "/account"]);
  expect([...requests()].sort()).toEqual([
    "/v1/examinations-marked",
    "/v1/examinations-to-mark",
  ]);
});

test("an invigilator is shown the examinations and the candidates", () => {
  answerRequests(() => ({ data: [] }));
  const host = show(member(["invigilator"], INVIGILATOR_SCOPES));
  expect(navigation(host)).toEqual(["Examinations", "Candidates"]);
});

test("the path of an area the roles do not give shows no screen of it", () => {
  window.history.replaceState(null, "", "/settings/staff-members");
  const host = show(member(["marker"], ["marks:write"]));
  expect(headingOf(host)).toBe("Page not found");
});

/** platform/staff-interface/loading#Area opened once its link is neared */
test("an area whose link was pointed at or focused takes the place of the one before, with nothing between", async () => {
  answerRequests(() => ({ data: [] }));
  const host = show(member(["invigilator"], INVIGILATOR_SCOPES));
  await expect.poll(() => headingOf(host)).toBe("Examinations");
  const link = [...host.querySelectorAll<HTMLElement>("nav a")].find(
    ({ textContent }) => textContent === "Candidates",
  );

  link?.focus();
  await vi.dynamicImportSettled();
  // While the code of an area is awaited, the page has no heading.
  const headings = new Set<string | undefined>();
  const watching = new MutationObserver(() => headings.add(headingOf(host)));
  watching.observe(host, { childList: true, subtree: true });
  onTestFinished(() => watching.disconnect());
  link?.click();

  await expect.poll(() => headingOf(host)).toBe("Candidates");
  expect([...headings]).toEqual(["Candidates"]);
});

// A screen whose code is held is shown by the next frames. React reveals
// one whose code it had to await 300 ms later at the soonest.

/** platform/staff-interface/loading#Area opened once its link is neared */
test("a staff member's first screen is shown with its code", async () => {
  answerRequests(() => ({ data: [] }));
  // An author, whose first area no test of this file has shown.
  const author = member(["author"], ["content:read", "content:write"]);
  await preloadFirstScreen(author, "/");

  const host = show(author);
  await drawn();

  expect(headingOf(host)).toBe("Questions");
});

test("an administrator who changes their own name is shown by it at once", async () => {
  const me = member(["administrator"], ["audit:read"]);
  let name = me.display_name;
  answerRequests((path) =>
    path === "/v1/me"
      ? { ...me, display_name: name }
      : {
          ...me,
          display_name: name,
          active: true,
          enrolled: true,
          sign_in_link: null,
          created_at: "2027-01-11T08:00:00Z",
        },
  );
  function Session(): ReactNode {
    const [own, setOwn] = useState(me);
    return <Shell me={own} onChanged={setOwn} onSignedOut={() => undefined} />;
  }
  window.history.replaceState(null, "", `/settings/staff-members/${me.id}`);
  const { host } = showScreen(<Session />);
  const save = await shownButton(host, ENGLISH.save);
  name = "Ani Hartono";
  press(save);
  await expect
    .poll(() => host.querySelector("header a[href='/account']")?.textContent)
    .toBe(name);
});

test("another language is chosen without the page leaving, or the choice losing the focus", async () => {
  window.history.replaceState(null, "", "/account");
  let isLeft = false;
  answerRequests((path, body) =>
    path === "/v1/me"
      ? Response.json(
          { ...member([], []), locale: body === undefined ? "en" : "id" },
          { headers: { etag: '"1"' } },
        )
      : { data: [] },
  );
  function Interface(): ReactNode {
    const [me, setMe] = useState<Me>({ ...member([], []), locale: "en" });
    const isIndonesian = me.locale === "id";
    return (
      <LocaleContext
        value={{
          language: isIndonesian ? "id" : "en",
          strings: isIndonesian ? INDONESIAN : ENGLISH,
        }}
      >
        <Shell me={me} onChanged={setMe} onSignedOut={() => undefined} />
      </LocaleContext>
    );
  }
  const { host } = showScreen(<Interface />);
  const language = page.getByRole("combobox", { name: "Language" });
  await expect.element(language).toBeVisible();
  const select = language.element() as HTMLSelectElement;
  select.addEventListener("blur", () => {
    isLeft = true;
  });
  select.focus();
  await userEvent.selectOptions(select, "id");

  await expect
    .poll(() => host.textContent)
    .toContain(ACCOUNT_IN_INDONESIAN.account.passwordHeading);
  expect({ isLeft, focused: document.activeElement }).toEqual({
    isLeft: false,
    focused: select,
  });
});
