import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import { useDraft } from "../../../src/forms/drafts.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { Account } from "../../../src/screens/account.tsx";
import { answerRequests, buttonOf, drawn, showScreen } from "../../support.tsx";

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
        onClick={(event) => {
          setText(event.currentTarget.dataset["typed"] ?? "");
        }}
      >
        Type
      </button>
      <button onClick={discard}>Send</button>
    </>
  );
}

/** The field of `draftKey` in a page that `owner` has just opened. */
async function opened(owner: string, draftKey: string) {
  const { host } = showScreen(<Field draftKey={draftKey} />, owner);
  await drawn();
  return {
    text: () => host.querySelector("output")?.textContent,
    type: async (typed = "Names the oxide, and") => {
      const button = buttonOf(host, "Type");
      button.dataset["typed"] = typed;
      button.click();
      await drawn();
    },
    send: () => {
      buttonOf(host, "Send").click();
    },
  };
}

/** Whether the browser asks before the page is left. */
function isAsking(): boolean {
  const leaving = new Event("beforeunload", { cancelable: true });
  window.dispatchEvent(leaving);
  return leaving.defaultPrevented;
}

/** platform/staff-interface#Browser killed half-way */
test("a mark half entered is there when its marker opens the interface again, until it is sent", async () => {
  await (await opened("stf_ani", "mark rsp_1")).type();
  expect(isAsking()).toBe(false);
  const again = await opened("stf_ani", "mark rsp_1");
  expect(again.text()).toBe("Names the oxide, and");
  again.send();
  expect((await opened("stf_ani", "mark rsp_1")).text()).toBe("");
});

/** platform/staff-interface#Another staff member at the same computer */
test("a draft is neither shown to another staff member nor left in the browser once they sign in", async () => {
  await (await opened("stf_ani", "mark rsp_1")).type();
  const other = await opened("stf_budi", "mark rsp_1");
  expect(other.text()).toBe("");
  expect(localStorage).toHaveLength(0);
});

test("a new question set outlives the browser, and a change of one does not", async () => {
  await (await opened("stf_ani", "question set")).type();
  expect(localStorage).toHaveLength(1);
  await (await opened("stf_ani", "revision sec_1")).type();
  expect(localStorage).toHaveLength(1);
});

test("what may name a candidate, or have been changed by a colleague since, stays in the page alone, and the browser asks before that is left", async () => {
  await (await opened("stf_ani", "incident /v1/incidents")).type();
  await (await opened("stf_ani", "revision cnt_1")).type();
  expect(localStorage).toHaveLength(0);
  expect(isAsking()).toBe(true);
});

test("a browser that keeps nothing more asks before the page is left", async () => {
  const storing = vi.spyOn(Storage.prototype, "setItem");
  storing.mockImplementation(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  onTestFinished(() => {
    storing.mockRestore();
  });
  await (await opened("stf_ani", "assembly")).type();
  expect(isAsking()).toBe(true);
});

/** The storage of another tab, whose changes the browser tells this page of. */
function otherTab(): Storage {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  onTestFinished(() => {
    frame.remove();
  });
  const { contentWindow: tab } = frame;
  if (tab === null) {
    throw new Error("the frame has no page");
  }
  return tab.localStorage;
}

/** platform/staff-interface#Two tabs with a new question each */
test("what is typed in one tab is neither written over nor deleted by another, and the browser asks before the tab that alone holds it is left", async () => {
  const here = await opened("stf_ani", "question");
  await here.type();
  const [name = ""] = Object.keys(localStorage);
  const other = otherTab();
  const written = JSON.stringify({ draft: "Of the other tab" });
  other.setItem(name, written);
  await expect.poll(isAsking).toBe(true);
  await here.type("Names the oxide, and why");
  expect(localStorage.getItem(name)).toBe(written);
  expect(here.text()).toBe("Names the oxide, and why");
  expect(isAsking()).toBe(true);
  here.send();
  expect(localStorage.getItem(name)).toBe(written);
  expect(isAsking()).toBe(false);
});

test("a tab whose kept draft another tab deletes holds it, and has the browser ask", async () => {
  await (await opened("stf_ani", "question")).type();
  const [name = ""] = Object.keys(localStorage);
  const other = otherTab();
  other.removeItem(name);
  await expect.poll(isAsking).toBe(true);
});

test("a tab that only read a draft follows the tab that writes it, and asks nothing", async () => {
  const other = otherTab();
  const name = "provatia-draft 5 stf_ani question";
  other.setItem(name, JSON.stringify({ draft: "Names" }));
  expect((await opened("stf_ani", "question")).text()).toBe("Names");
  let events = 0;
  const count = () => {
    events += 1;
  };
  window.addEventListener("storage", count);
  onTestFinished(() => {
    window.removeEventListener("storage", count);
  });
  other.setItem(name, JSON.stringify({ draft: "Names the oxide" }));
  other.removeItem(name);
  await expect.poll(() => events).toBeGreaterThan(1);
  expect(isAsking()).toBe(false);
});

test("signing out leaves no draft in the browser, nor one that another tab wrote", async () => {
  answerRequests(() => ({ data: [] }));
  let isSignedOut = false;
  const { host } = showScreen(
    <Account
      me={ANI}
      onChanged={() => undefined}
      onSignedOut={() => {
        isSignedOut = true;
      }}
    />,
  );
  await (await opened(ANI.id, "assembly")).type();
  expect(localStorage).toHaveLength(1);
  buttonOf(host, ENGLISH.account.signOut).click();
  await expect.poll(() => isSignedOut).toBe(true);
  expect(localStorage).toHaveLength(0);
});
