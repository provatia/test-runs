import type { Scope } from "@provatia/platform-client";
import {
  AttemptCompletedEvent,
  type AttemptId,
  AttemptLoadedEvent,
  PlayerFailedEvent,
  ProblemError,
} from "@provatia/player";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ContentScreen } from "../../../../src/screens/item-bank/content.tsx";
import { PreviewScreen } from "../../../../src/screens/item-bank/preview.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const { itemBank: words } = ITEM_BANK;

/** What a refused deletion states when nothing references the content. */
const UNREFERENCED = {
  examinations: 0,
  test_versions: [],
  content: [],
  deliveries: [],
};

/** The refusal of a deletion of content that `referencedBy` keeps. */
async function inUse(referencedBy: object): Promise<Response> {
  const problem = (await refused(409, "content_in_use").json()) as object;
  return Response.json(
    { ...problem, referenced_by: { ...UNREFERENCED, ...referencedBy } },
    { status: 409, headers: { "Content-Type": "application/problem+json" } },
  );
}

/** The content `id` of `version` versions, tagged with their number. */
function contentOf(id: "itm_1" | "tst_1", version: number): Response {
  const content = {
    id,
    kind: id === "itm_1" ? "item" : "test",
    title: "Mars",
    qti_identifier: "mars",
    version,
    created_at: "2026-12-05T09:00:00Z",
  };
  return Response.json(content, {
    headers: { ETag: `"${String(version)}"` },
  });
}

/**
 * Asks for the deletion that `host` offers and confirms it, after `onAsked`,
 * and returns what the dialog said.
 */
async function confirmed(
  host: HTMLElement,
  onAsked: () => void = () => undefined,
): Promise<string> {
  press(await shownButton(host, ENGLISH.more));
  press(await shownButton(host, words.delete));
  await expect.poll(() => document.querySelector("dialog")).not.toBeNull();
  // The dialog leaves out a press that comes as it opens.
  await drawn();
  settle();
  onAsked();
  const dialog = document.querySelector("dialog") ?? host;
  const said = dialog.textContent;
  press(buttonOf(dialog, words.delete));
  return said;
}

/**
 * The page of the content `id`, whose deletion `answer` answers, once a staff
 * member with `scopes` has asked for it and confirmed it.
 */
async function deleting(
  id: "itm_1" | "tst_1",
  answer: (headers: Headers) => unknown,
  scopes: readonly Scope[] = ["content:read", "content:write"],
) {
  let isAsked = false;
  const requests = answerRequests((path, _, headers) => {
    if (path === `/v1/content/${id}` && isAsked) {
      return answer(headers);
    }
    if (path.endsWith("/description")) {
      return {
        title: "Mars",
        question_kinds: [],
        outcomes: [],
        vendor_extensions: [],
        companion_materials: [],
      };
    }
    if (path.startsWith("/v1/examinations")) {
      return { data: [{ id: "exm_1", title: "Resit of May" }] };
    }
    if (path === `/v1/content/${id}`) {
      return contentOf(id, 1);
    }
    return /\/(references|topics)/.test(path)
      ? { data: [] }
      : refused(404, "not_found");
  });
  const { host } = showScreen(
    <Toasts>
      <ContentScreen id={id} scopes={scopes} />
    </Toasts>,
  );
  await confirmed(host, () => {
    isAsked = true;
  });
  return { host, requests };
}

test("a refused deletion names the tests and the question sets that hold a question, and asks for none of them", async () => {
  const { host, requests } = await deleting("itm_1", () =>
    inUse({
      test_versions: [
        { test: "tst_1", title: "Planets", version: 1 },
        { test: "tst_1", title: "Planets", version: 2 },
      ],
      content: [{ content: "sec_1", title: "Inner planets", version: 3 }],
    }),
  );
  await expect
    .poll(() =>
      Array.from(host.querySelectorAll("dd a"), (link) => [
        link.textContent,
        link.getAttribute("href"),
      ]),
    )
    .toEqual([
      ["Planets version 1", "/item-bank/tst_1/versions/1"],
      ["Planets version 2", "/item-bank/tst_1/versions/2"],
      ["Inner planets", "/item-bank/sec_1"],
    ]);
  expect(requests().filter((path) => /tst_1|sec_1/.test(path))).toEqual([]);
});

test.for<[string, readonly Scope[], string]>([
  ["states how many to an author", [], "2"],
  [
    "lists them to who reads examinations",
    ["examinations:read"],
    "Resit of May",
  ],
])(
  "a refused deletion of a test that examinations offer %s",
  async ([, scopes, shown]) => {
    const { host } = await deleting("tst_1", () => inUse({ examinations: 2 }), [
      "content:read",
      "content:write",
      ...scopes,
    ]);
    await expect
      .poll(() => host.querySelector("dt")?.textContent)
      .toBe(words.usedByExaminations);
    await expect.poll(() => host.querySelector("dd")?.textContent).toBe(shown);
  },
);

/** platform/staff-interface/actions#Version stored while a deletion is asked about */
test("a question that a colleague gave another version meanwhile is kept, and its deletion asked about again", async () => {
  let isDeleted = false;
  const { host } = await deleting("itm_1", (headers) => {
    const tag = headers.get("if-match");
    if (tag === null) {
      return contentOf("itm_1", 2);
    }
    if (tag !== '"2"') {
      return refused(412, "precondition_failed");
    }
    isDeleted = true;
    return new Response(null, { status: 204 });
  });
  await expect
    .poll(() => host.textContent)
    .toContain(words.changedBeforeDeletion);
  expect(isDeleted).toBe(false);

  expect(await confirmed(host)).toContain(words.deleteConsequences(2));
  await expect.poll(() => isDeleted).toBe(true);
});

/** Lets the time of the page go on only as the test says. */
function holdTime(): void {
  vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
}

/** What `host` says, a second later than when it was last asked. */
async function saidLater(host: Element): Promise<string> {
  await vi.advanceTimersByTimeAsync(1000);
  return host.textContent;
}

/** platform/staff-interface/questions#Question deleted while a colleague previews it */
test("a question that a preview holds up is deleted at one press, once the preview is gone", async () => {
  holdTime();
  let asked = 0;
  const { host } = await deleting("itm_1", () => {
    asked += 1;
    return asked < 4 ? inUse({}) : new Response(null, { status: 204 });
  });
  await expect
    .poll(() => host.textContent)
    .toContain(words.deletedAfterPreview);
  expect(host.textContent).not.toContain(ENGLISH.problems.content_in_use);
  await expect
    .poll(() => saidLater(document.body))
    .toContain(words.isDeleted("Mars"));
  expect(asked).toBe(4);
});

/** platform/staff-interface/questions#Preview that does not end */
test("a deletion that a preview holds up for 15 seconds is asked for no more, and the page says so", async () => {
  holdTime();
  let asked = 0;
  const { host } = await deleting("tst_1", () => {
    asked += 1;
    return inUse({});
  });
  await expect
    .poll(() => saidLater(host), { timeout: 10_000 })
    .toContain(words.keptByPreview);
  await saidLater(host);
  expect(asked).toBe(15);
});

/** What the player tells once its attempt was terminated. */
const terminated = () =>
  new AttemptCompletedEvent("att_1" as AttemptId, "terminated", true);

/** What it tells where the kernel removed the attempt before it heard so. */
const removed = () =>
  new PlayerFailedEvent(
    new ProblemError(404, {
      type: "about:blank",
      title: "Not Found",
      status: 404,
      code: "not_found",
      detail: "no attempt is att_1",
    }),
  );

/** platform/staff-interface/questions#Question deleted while a colleague previews it */
test.for([
  ["the deletion of its question", terminated, 60_000, words.previewDeleted, 0],
  ["a deletion told of late", removed, 60_000, words.previewDeleted, 0],
  ["its own expiry", terminated, -1, words.previewCompleted, 1],
] as const)(
  "a preview that %s ended says so",
  async ([, told, left, said, starts]) => {
    answerRequests((path) =>
      path.endsWith("/description")
        ? { title: "Mars" }
        : path === "/v1/previews"
          ? {
              id: "prv_1",
              kernel_url: "https://kernel.example.org/",
              attempt: "att_1",
              candidate_session_token: "token",
              expires_at: new Date(Date.now() + left).toISOString(),
            }
          : new Promise(() => undefined),
    );
    const { host } = showScreen(<PreviewScreen id="itm_1" version={1} />);
    const player = () => host.querySelector("provatia-player");
    await expect.poll(player).not.toBeNull();
    player()?.dispatchEvent(
      new AttemptLoadedEvent("att_1" as AttemptId, undefined),
    );
    player()?.dispatchEvent(told());
    await expect
      .poll(() => host.querySelector("[role=status]")?.textContent)
      .toBe(said);
    expect(
      Array.from(host.querySelectorAll("button")).filter(
        ({ textContent }) => textContent === words.previewAgain,
      ),
    ).toHaveLength(starts);
  },
);
