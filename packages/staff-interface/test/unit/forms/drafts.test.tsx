import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH as ACCOUNT } from "../../../src/locales/account/english.ts";
import { useOperation } from "../../../src/api/operation.ts";
import { writeHolder } from "../../../src/api/staff-session.ts";
import { useDraft, useSavedDraft } from "../../../src/forms/drafts.tsx";
import { Account } from "../../../src/screens/account.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  otherTab,
  refused,
  showScreen,
} from "../../support.tsx";

const ANI: Me = {
  id: "stf_ani",
  email_address: "ani@example.org",
  display_name: "Ani Wulandari",
  roles: ["marker"],
  scopes: ["marks:write"],
  locale: null,
  photos_held: false,
  assignments: [],
};

/** A field whose text is kept under `draftKey`. */
function Field({ draftKey }: { readonly draftKey: string }): ReactNode {
  const [text, setText, discard] = useDraft(draftKey, "");
  return (
    <>
      <output>{text}</output>
      <button
        onClick={(event) => setText(event.currentTarget.dataset["typed"] ?? "")}
      >
        Type
      </button>
      <button onClick={discard}>Send</button>
    </>
  );
}

/** What a field holds once it is typed in, unless a test says otherwise. */
const TYPED = "Names the oxide, and";

/** The field of `draftKey` in a page that `owner` has just opened. */
async function opened(owner: string, draftKey: string) {
  const { host } = showScreen(<Field draftKey={draftKey} />, owner);
  await drawn();
  return {
    text: () => host.querySelector("output")?.textContent,
    type: async (typed = TYPED) => {
      const button = buttonOf(host, "Type");
      button.dataset["typed"] = typed;
      button.click();
      await drawn();
    },
    send: () => buttonOf(host, "Send").click(),
  };
}

/** Whether the browser keeps `text`, in whatever way. */
function isKept(text: string): boolean {
  return Object.values(localStorage).some((kept) =>
    String(kept).includes(text),
  );
}

/** Whether the browser asks before the page is left. */
function isAsking(): boolean {
  const leaving = new Event("beforeunload", { cancelable: true });
  window.dispatchEvent(leaving);
  return leaving.defaultPrevented;
}

/** platform/staff-interface/actions#Browser killed half-way */
test("a mark half entered is there when its marker opens the interface again, until it is sent", async () => {
  await (await opened("stf_ani", "mark rsp_1")).type();
  expect(isAsking()).toBe(false);
  const again = await opened("stf_ani", "mark rsp_1");
  expect(again.text()).toBe(TYPED);
  again.send();
  expect((await opened("stf_ani", "mark rsp_1")).text()).toBe("");
});

/** platform/staff-interface/actions#Another staff member at the same computer */
test("a draft is neither shown to another staff member nor left in the browser once they sign in", async () => {
  await (await opened("stf_ani", "mark rsp_1")).type();
  const other = await opened("stf_budi", "mark rsp_1");
  expect(other.text()).toBe("");
  expect(isKept(TYPED)).toBe(false);
});

test("a new question set outlives the browser, and a change of one does not", async () => {
  await (await opened("stf_ani", "question set")).type("A new set");
  expect(isKept("A new set")).toBe(true);
  await (await opened("stf_ani", "revision sec_1")).type("A change");
  expect(isKept("A change")).toBe(false);
});

test("what may name a candidate, or have been changed by a colleague since, stays in the page alone, and the browser asks before that is left", async () => {
  await (await opened("stf_ani", "incident /v1/incidents")).type();
  await (await opened("stf_ani", "revision cnt_1")).type();
  expect(isKept(TYPED)).toBe(false);
  expect(isAsking()).toBe(true);
});

test("a browser that keeps nothing more asks before the page is left", async () => {
  const { type } = await opened("stf_ani", "assembly");
  const storing = vi.spyOn(Storage.prototype, "setItem");
  storing.mockImplementation(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  onTestFinished(() => storing.mockRestore());
  await type();
  expect(isAsking()).toBe(true);
});

/** The name the browser keeps the draft of the question under. */
const QUESTION = "provatia-draft 1 question";

/** What another tab writes there. */
const OF_THE_OTHER = JSON.stringify({ draft: "Of the other tab" });

/** platform/staff-interface/actions#Two tabs with a new question each */
test("what is typed in one tab is neither written over nor deleted by another, and the browser asks before the tab that alone holds it is left", async () => {
  const here = await opened("stf_ani", "question");
  await here.type();
  expect(isAsking()).toBe(false);
  otherTab().setItem(QUESTION, OF_THE_OTHER);
  expect(isAsking()).toBe(true);
  await here.type("Names the oxide, and why");
  expect(localStorage.getItem(QUESTION)).toBe(OF_THE_OTHER);
  expect(here.text()).toBe("Names the oxide, and why");
  expect(isAsking()).toBe(true);
  here.send();
  expect(localStorage.getItem(QUESTION)).toBe(OF_THE_OTHER);
  expect(isAsking()).toBe(false);
});

/** platform/staff-interface/actions#Question begun in a tab that was open before */
test.each([
  ["an empty question", undefined],
  ["what the other tab had written by then", "Of the other"],
])(
  "a tab that shows %s leaves what the other tab has kept since",
  async (_, before) => {
    const other = otherTab();
    writeHolder("stf_ani");
    if (before !== undefined) {
      other.setItem(QUESTION, JSON.stringify({ draft: before }));
    }
    const here = await opened("stf_ani", "question");
    expect(here.text()).toBe(before ?? "");
    other.setItem(QUESTION, OF_THE_OTHER);
    expect(isAsking()).toBe(false);
    await here.type();
    expect(localStorage.getItem(QUESTION)).toBe(OF_THE_OTHER);
    expect(isAsking()).toBe(true);
    // A screen that is opened now shows what the browser keeps.
    here.send();
    expect((await opened("stf_ani", "question")).text()).toBe(
      "Of the other tab",
    );
  },
);

test("a screen opened again shows what another tab has kept since", async () => {
  const other = otherTab();
  const { host, show } = showScreen(null);
  const text = async () => {
    show(<Field draftKey="question" />);
    await drawn();
    const shown = host.querySelector("output")?.textContent;
    show(null);
    return shown;
  };
  other.setItem(QUESTION, JSON.stringify({ draft: "Of the other" }));
  expect(await text()).toBe("Of the other");
  other.setItem(QUESTION, OF_THE_OTHER);
  expect(await text()).toBe("Of the other tab");
});

test("a tab whose kept draft another tab deletes holds it, and has the browser ask, until it is typed on in", async () => {
  const here = await opened("stf_ani", "question");
  await here.type();
  otherTab().removeItem(QUESTION);
  expect(isAsking()).toBe(true);
  await here.type("Names the oxide, and why");
  expect(isKept("Names the oxide, and why")).toBe(true);
  expect(isAsking()).toBe(false);
});

/** The screen of one's own account, with its way to sign out, and `beside`. */
function showAccount(answer: () => unknown, beside?: ReactNode) {
  answerRequests((path) => (path === "/v1/sign-out" ? answer() : { data: [] }));
  let isSignedOut = false;
  const { host } = showScreen(
    <>
      <Account
        me={ANI}
        onChanged={() => undefined}
        onSignedOut={() => {
          isSignedOut = true;
        }}
      />
      {beside}
    </>,
  );
  const dialog = () => document.querySelector<HTMLElement>("dialog:modal");
  /** Presses "Sign out", and resolves with the question that is asked. */
  const press = async () => {
    buttonOf(host, ACCOUNT.account.signOut).click();
    await expect.poll(dialog).not.toBeNull();
    return dialog() ?? host;
  };
  return {
    host,
    dialog,
    press,
    isSignedOut: () => isSignedOut,
    signOut: async () => {
      buttonOf(await press(), ACCOUNT.account.signOut).click();
      await expect.poll(() => isSignedOut).toBe(true);
    },
  };
}

/** platform/staff-interface/actions#Typed on after signing out in another tab */
test("signing out leaves no draft in the browser, nor one that another tab wrote, or goes on writing", async () => {
  const other = await opened(ANI.id, "assembly");
  await other.type();
  expect(isKept(TYPED)).toBe(true);
  await showAccount(() => ({})).signOut();
  expect(localStorage).toHaveLength(0);
  await other.type("Names the oxide, and why");
  expect(localStorage).toHaveLength(0);
  expect(isAsking()).toBe(true);
});

test("signing out asks first when another tab has kept something since the screen was opened", async () => {
  const { press } = showAccount(() => ({}));
  otherTab().setItem(QUESTION, OF_THE_OTHER);
  expect((await press()).textContent).toContain(
    ACCOUNT.account.signOutConsequences,
  );
});

test("signing out asks nothing where nothing was begun, and asks first for what the page alone holds", async () => {
  const { host, dialog, press, isSignedOut } = showAccount(
    () => ({}),
    <Field draftKey="incident" />,
  );
  buttonOf(host, ACCOUNT.account.signOut).click();
  await expect.poll(isSignedOut).toBe(true);
  expect(dialog()).toBeNull();
  const field = buttonOf(host, "Type");
  field.dataset["typed"] = TYPED;
  field.click();
  await drawn();
  expect((await press()).textContent).toContain(
    ACCOUNT.account.signOutConsequences,
  );
});

test("signing out leaves no draft either when the staff session had ended before", async () => {
  await (await opened(ANI.id, "assembly")).type();
  await showAccount(() => refused(401, "unauthenticated")).signOut();
  expect(localStorage).toHaveLength(0);
});

test("signing out leaves what a colleague has the browser keep who has signed in since", async () => {
  const { signOut } = showAccount(() => refused(401, "unauthenticated"));
  writeHolder("stf_budi");
  otherTab().setItem(QUESTION, OF_THE_OTHER);
  await signOut();
  expect((await opened("stf_budi", "question")).text()).toBe(
    "Of the other tab",
  );
});

/** platform/staff-interface/actions#Staff session ended after the answer was lost */
test("what may have been stored is asked for under its key until that is known, also after a refusal that says nothing of it", async () => {
  function Question(): ReactNode {
    const { isSaving, save } = useSavedDraft("question", "", useOperation(), {
      requestOf: (title) => ({ path: "/v1/items", body: { title } }),
      asChangeOf: (title) => title,
    });
    return (
      <button disabled={isSaving} onClick={() => save(() => undefined)}>
        Save
      </button>
    );
  }
  const keys: (string | null)[] = [];
  answerRequests((path, _, headers) => {
    if (path === "/v1/items") {
      keys.push(headers.get("Idempotency-Key"));
    }
    return keys.length === 1
      ? Promise.reject(new TypeError("Failed to fetch"))
      : keys.length === 2
        ? refused(401, "unauthenticated")
        : { id: "itm_1" };
  });
  const { host } = showScreen(<Question />);
  const button = buttonOf(host, "Save") as HTMLButtonElement;
  for (const count of [1, 2, 3]) {
    button.click();
    await expect.poll(() => keys).toHaveLength(count);
    await expect.poll(() => button.disabled).toBe(false);
  }
  expect(new Set(keys).size).toBe(1);
});
