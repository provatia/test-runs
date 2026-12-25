import type { Me } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { beforeAll, beforeEach, expect, test } from "vitest";

import { ENGLISH } from "../../../src/locales/english.ts";
import { preloadFirstScreen, Shell } from "../../../src/screens/shell.tsx";
import {
  answerRequests,
  drawn,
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

/** platform/staff-interface/navigation#Marker signed in */
test("a marker is shown the marking, and no navigation, since it is all there is", async () => {
  const requests = answerRequests(() => ({ examinations: [] }));
  const host = show(member(["marker"], ["marks:write"]));
  await expect.poll(() => headingOf(host)).toBe("Marking");
  expect(host.querySelector("nav")).toBeNull();
  expect(
    [...host.querySelectorAll("a")].map((link) => link.getAttribute("href")),
  ).toEqual(["/", "/account"]);
  expect(requests()).toEqual(["/v1/examinations-to-mark"]);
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

// A screen whose code is held is shown by the next frames. React reveals
// one whose code it had to await 300 ms later at the soonest.

/** platform/staff-interface/loading#Area opened once its link is neared */
test("an area whose link was pointed at or focused is shown at once when it is opened", async () => {
  answerRequests(() => ({ data: [] }));
  const host = show(member(["invigilator"], INVIGILATOR_SCOPES));
  await expect.poll(() => headingOf(host)).toBe("Examinations");
  const link = [...host.querySelectorAll<HTMLElement>("nav a")].find(
    ({ textContent }) => textContent === "Candidates",
  );

  link?.focus();
  // Its code arrives, and the part's own wait for it ends before a frame.
  await import("../../../src/screens/candidates/index.tsx");
  await new Promise(requestAnimationFrame);
  link?.click();
  await drawn();

  expect(headingOf(host)).toBe("Candidates");
});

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
