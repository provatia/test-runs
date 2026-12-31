import "../../../src/staff.css";

import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as ACCOUNT } from "../../../src/locales/account/english.ts";
import { onSessionEnded, request } from "../../../src/api/api.ts";
import { type Operation, useOperation } from "../../../src/api/operation.ts";
import { Form } from "../../../src/forms/form.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { IdentityAsking } from "../../../src/screens/identity/asking.tsx";
import { OwnSessions } from "../../../src/screens/own-sessions.tsx";
import { Toasts } from "../../../src/toast.tsx";
import { answerRequests, buttonOf, showScreen } from "../../support.tsx";

const load = vi.hoisted(() => vi.fn());
vi.mock(
  import("../../../src/screens/identity/question.tsx"),
  (importOriginal) => {
    load();
    return importOriginal();
  },
);

const PASSWORD = "tujuh belas huruf";

/** A refusal with the status `status` and the code `code`. */
function refusal(status: number, code: string): Response {
  return Response.json(
    { type: "about:blank", title: "", status, code },
    { status, headers: { "Content-Type": "application/problem+json" } },
  );
}

/** The dialog that is open. */
function dialog(): HTMLDialogElement | null {
  return document.querySelector("dialog:modal");
}

/** The field `name` of the dialog. */
function field(name: string): HTMLInputElement {
  const found = dialog()?.querySelector<HTMLInputElement>(
    `input[name=${name}]`,
  );
  if (found == null) {
    throw new Error(`the dialog has no field ${name}`);
  }
  return found;
}

/**
 * A screen whose button resets a sign-in, which the platform asks to confirm
 * until the code 123456 is given; `done` holds what the resets answered.
 */
function resetting() {
  const done: unknown[] = [];
  let isConfirmed = false;
  function Reset({ of }: { readonly of: string }): ReactNode {
    const operation: Operation = useOperation();
    return (
      <Form
        operation={operation}
        onSubmit={async () => {
          const answer = await operation.send(
            "POST",
            `/v1/staff-members/${of}/reset`,
            { act: `Reset ${of}?` },
          );
          done.push(answer?.value);
        }}
      >
        <button type="submit">{of}</button>
      </Form>
    );
  }
  const requests = answerRequests((path, body) => {
    if (path === "/v1/me/confirmation") {
      isConfirmed = body?.includes('"123456"') === true;
      return isConfirmed
        ? new Response(null, { status: 204 })
        : refusal(403, "reauthentication_failed");
    }
    return isConfirmed ? { path } : refusal(403, "confirmation_required");
  });
  const { host } = showScreen(
    <>
      <Reset of="Ani" />
      <Reset of="Budi" />
      <IdentityAsking />
    </>,
  );
  return { host, done, requests };
}

// The first of the file, since what it asks for is loaded once.
test("the question's code has come before it is asked, since an update takes it away", async () => {
  const { requests } = resetting();
  await expect.poll(() => load.mock.calls.length).toBe(1);
  expect(requests()).toEqual([]);
});

/** platform/staff-interface/loading#Form that waits for a password */
test("a form behind the question does not say that it is still working", async () => {
  const { host } = resetting();
  buttonOf(host, "Ani").click();
  await expect.poll(dialog).not.toBeNull();
  const working = () =>
    [...host.querySelectorAll<HTMLElement>(".staff-fetching")].find(
      ({ textContent }) => textContent === ENGLISH.underWay,
    );
  await expect.poll(working, { timeout: 3000 }).toBeDefined();
  expect(working()?.checkVisibility()).toBe(false);
});

test("a request that asks who the staff member is goes on once they confirm, without a second press", async () => {
  const { host, done, requests } = resetting();
  buttonOf(host, "Ani").focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(dialog).not.toBeNull();
  expect(dialog()?.querySelector("h2")?.textContent).toBe("Reset Ani?");

  await userEvent.fill(field("password"), PASSWORD);
  await userEvent.fill(field("code"), "000000");
  await expect
    .poll(() => dialog()?.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.problems.reauthentication_failed);
  expect(field("code").value).toBe("");
  expect(field("password").value).toBe(PASSWORD);

  await userEvent.fill(field("code"), "123456");
  await expect
    .poll(() => done)
    .toEqual([{ path: "/v1/staff-members/Ani/reset" }]);
  expect(dialog()).toBeNull();
  expect(document.activeElement).toBe(buttonOf(host, "Ani"));
  expect(requests()).toEqual([
    "/v1/staff-members/Ani/reset",
    "/v1/me/confirmation",
    "/v1/me/confirmation",
    "/v1/staff-members/Ani/reset",
  ]);
});

/** platform/staff-interface/actions#Question left */
test("a question left with Escape does nothing, says nothing, and gives the focus back", async () => {
  const { host, done, requests } = resetting();
  buttonOf(host, "Ani").focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(dialog).not.toBeNull();
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => done).toEqual([undefined]);
  expect(dialog()).toBeNull();
  expect(document.activeElement).toBe(buttonOf(host, "Ani"));
  expect(host.querySelector("[role=alert]")).toBeNull();
  expect(requests()).toEqual(["/v1/staff-members/Ani/reset"]);
});

test("two requests that ask at once are answered with one question", async () => {
  const { host, done } = resetting();
  buttonOf(host, "Ani").click();
  buttonOf(host, "Budi").click();
  await expect.poll(dialog).not.toBeNull();
  await userEvent.fill(field("password"), PASSWORD);
  await userEvent.fill(field("code"), "123456");
  await expect.poll(() => done.length).toBe(2);
  expect(done).not.toContain(undefined);
  expect(document.querySelectorAll("dialog")).toHaveLength(0);
});

test("a question left empty names both fields, and is not sent as a wrong password", async () => {
  const { host } = resetting();
  const requests = answerRequests(() => refusal(403, "confirmation_required"));
  buttonOf(host, "Ani").click();
  await expect.poll(dialog).not.toBeNull();
  buttonOf(dialog() ?? host, ENGLISH.identity.confirm).click();
  await expect
    .poll(() =>
      [...(dialog()?.querySelectorAll(".provatia-field-error") ?? [])].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([ENGLISH.signIn.missingPassword, ENGLISH.signIn.missingCode]);
  expect(document.activeElement).toBe(field("password"));

  // The next press names the code alone.
  await userEvent.fill(field("password"), PASSWORD);
  buttonOf(dialog() ?? host, ENGLISH.identity.confirm).click();
  await expect.poll(() => document.activeElement).toBe(field("code"));
  expect(requests()).not.toContain("/v1/me/confirmation");
});

test("a request refused with a cookie that was just replaced is sent again, and the staff session has not ended", async () => {
  let ended = 0;
  onTestFinished(
    onSessionEnded(() => {
      ended += 1;
    }),
  );
  let isGone = false;
  let asked = 0;
  answerRequests((path) => {
    if (path === "/v1/me") {
      return isGone ? refusal(401, "unauthenticated") : {};
    }
    asked += 1;
    return isGone || asked === 1 ? refusal(401, "unauthenticated") : {};
  });
  expect(await request("GET", "/v1/examinations")).toMatchObject({ ok: true });
  expect(ended).toBe(0);
  isGone = true;
  expect(await request("GET", "/v1/examinations")).toMatchObject({ ok: false });
  expect(ended).toBe(1);
});

/** platform/staff-interface/settings#Others ended at once */
test("one's own staff sessions name their browsers, and all but the one in use are ended at once", async () => {
  const session = (id: string, current: boolean, header: string | null) => ({
    id,
    current,
    user_agent: header,
    started_at: "2026-12-23T01:00:00Z",
    last_request_at: "2026-12-23T02:00:00Z",
  });
  const own = session("sts_1", true, "Mozilla/5.0 (Windows NT 10.0) Firefox/1");
  let held = [
    session("sts_2", false, "Mozilla/5.0 (iPhone) Version/26.0 Safari/604.1"),
    own,
    session("sts_3", false, null),
  ];
  answerRequests((path) => {
    if (path.endsWith("/end-others")) {
      held = [own];
      return { ended: 2 };
    }
    return { data: held };
  });
  const words = ACCOUNT.ownSessions;
  const { host } = showScreen(
    <Toasts>
      <OwnSessions />
    </Toasts>,
  );
  const titles = () =>
    [...host.querySelectorAll(".provatia-row-title")].map(
      ({ textContent }) => textContent,
    );
  await expect
    .poll(titles)
    .toEqual(["Firefox on Windows", "Safari on iPhone", words.unknown]);
  expect(host.querySelector("li")?.textContent).toContain(words.current);
  expect(host.querySelector("li button")?.ariaLabel).toBe(
    words.endOf("Safari on iPhone"),
  );
  buttonOf(host, words.endOthers).click();
  await expect.poll(titles).toEqual(["Firefox on Windows"]);
  expect(host.querySelector("button")).toBeNull();
  expect(host.querySelector("[role=status]")?.textContent).toBe(words.ended(2));
});
