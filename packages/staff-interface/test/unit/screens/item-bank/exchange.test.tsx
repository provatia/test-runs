/** Exchanging questions of a test that has no assembly. */
import type { ListedContent, QuestionsOfTest } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ChangedTest } from "../../../../src/screens/item-bank/assembly/screens.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const { assembly, exchange: words } = ITEM_BANK;

/** The most points of each item that declares them. */
const POINTS: Readonly<Record<string, { readonly points: number }>> = {
  itm_mars: { points: 1 },
  itm_earth: { points: 1 },
  itm_saturn: { points: 2.5 },
};

/** The content object `id` in version `version`. */
function listed(id: string, title: string, version = 1): ListedContent {
  return {
    id,
    kind: id.startsWith("tst") ? "test" : "item",
    title,
    qti_identifier: id,
    version,
    created_at: "2026-12-05T09:00:00Z",
    ...(id.startsWith("tst")
      ? {}
      : { question_kinds: ["choice"], ...POINTS[id] }),
  };
}

/** The questions of version `version` of the test, which holds `mars`. */
function held(version: number, mars = 1): QuestionsOfTest {
  const question = {
    version: 1,
    question_kinds: ["choice" as const],
    exchangeable: true,
  };
  return {
    version,
    parts: [
      {
        identifier: "P",
        sections: [
          {
            identifier: "S",
            title: "Planets",
            questions: [
              {
                ...question,
                version: mars,
                place: "I1",
                item: "itm_mars",
                title: "Mars",
                points: 1,
              },
              {
                ...question,
                place: "I2",
                item: "itm_venus",
                title: "Venus",
              },
            ],
          },
          {
            identifier: "SET",
            title: "Moons",
            questions: [
              {
                ...question,
                place: "I3",
                item: "itm_moon",
                title: "Moon",
                points: 1,
                exchangeable: false,
              },
            ],
          },
        ],
      },
    ],
  };
}

/** What the API says of a refusal, in English alone. */
const DETAIL = "in the words of the API";

/** A refusal of a request, as the API gives one. */
function refused(status: number, code: string, fields: readonly string[] = []) {
  return Response.json(
    {
      status,
      code,
      detail: DETAIL,
      errors: fields.map((field) => ({ field, detail: DETAIL })),
    },
    { status, headers: { "Content-Type": "application/problem+json" } },
  );
}

/**
 * Shows the exchange of the questions of a test, whose saving `onSaved`
 * answers, given what is sent. The bank has a second version of "Mars",
 * `later`.
 */
function showExchange(
  onSaved: (body: unknown) => unknown,
  stored: () => QuestionsOfTest = () => held(1),
  later = listed("itm_mars", "Mars", 2),
): HTMLElement {
  answerRequests((path, body) => {
    if (body !== undefined) {
      return onSaved(JSON.parse(body));
    }
    const [, , kind, id = ""] = path.split("/");
    if (kind === "tests") {
      return path.endsWith("/questions")
        ? stored()
        : refused(409, "test_not_assembled");
    }
    if (path.startsWith("/v1/content?ids=")) {
      return { data: path.endsWith("itm_mars") ? [later] : [] };
    }
    return path.startsWith("/v1/content?")
      ? {
          data: [
            listed("itm_earth", "Earth"),
            listed("itm_saturn", "Saturn"),
            listed("itm_pluto", "Pluto"),
            later,
          ],
        }
      : path.startsWith("/v1/topics")
        ? { data: [] }
        : listed(id, "Planets", stored().version);
  });
  showScreen(
    <Toasts>
      <ChangedTest id="tst_1" />
    </Toasts>,
  );
  // The dialog stands at the end of the page.
  return document.body;
}

/** Expects the dialog to say `why` of the question `title`, and to offer none. */
function expectNotOffered(page: HTMLElement, title: string, why: string): void {
  expect(page.querySelector("dialog")?.textContent).toContain(why);
  expect(() => buttonOf(page, words.useTitle(title))).toThrow();
}

test("a question of other points, or of none, says so and is not offered, and one of the same takes the place until it is put back", async () => {
  const page = showExchange(() => undefined);
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  const earth = await shownButton(page, words.useTitle("Earth"));
  const asked = ` \u00b7 ${words.mustGive(1)}`;
  expectNotOffered(page, "Saturn", `${words.points(2.5)}${asked}`);
  expectNotOffered(page, "Pluto", `${words.noPoints}${asked}`);
  expectNotOffered(page, "Mars", `${words.points(1)} \u00b7 ${words.isTaken}`);
  earth.click();
  await expect.poll(() => page.querySelector("dialog")).toBeNull();
  expect(page.textContent).toContain(words.inPlaceOf("Mars"));
  expect(page.textContent).toContain(words.takesPlace("Earth", "Mars"));
  expect(page.textContent).toContain(words.count(1));
  expect(page.textContent).not.toContain(words.notCompared);

  buttonOf(page, words.putBackTitle("Mars")).click();
  await expect.poll(() => page.textContent).toContain(words.count(0));
  expect(document.activeElement).toBe(
    buttonOf(page, words.exchangeTitle("Mars")),
  );
  buttonOf(page, assembly.submitRevision(2)).click();
  await expect.poll(() => page.textContent).toContain(words.none);
  buttonOf(page, words.exchangeTitle("Mars")).click();
  (await shownButton(page, words.useTitle("Earth"))).click();
  await expect.poll(() => page.textContent).toContain(words.count(1));
  expect(page.querySelector("[role=alert]")).toBeNull();
});

test("a question takes the place of one that states no points, and those of a question set stay", async () => {
  const page = showExchange(() => undefined);
  (await shownButton(page, words.exchangeTitle("Venus"))).click();
  (await shownButton(page, words.useTitle("Saturn"))).click();
  await expect.poll(() => page.textContent).toContain(words.notCompared);
  expect(page.textContent).toContain(words.ofQuestionSet);
  expect(() => buttonOf(page, words.exchangeTitle("Moon"))).toThrow();
});

test("the later version of a question that gives other points says so, and is not offered", async () => {
  const page = showExchange(
    () => undefined,
    () => held(1),
    { ...listed("itm_mars", "Mars", 2), points: 3 },
  );
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  await expect
    .poll(() => page.querySelector("dialog")?.textContent)
    .toContain(words.otherPoints("Mars", 3, 1));
  expect(() => buttonOf(page, words.useVersion(2))).toThrow();
});

test("the later version of a question takes its place, and a colleague's version leaves what was exchanged to be saved after it", async () => {
  const sent: unknown[] = [];
  let version = 1;
  const page = showExchange(
    (body) => {
      sent.push(body);
      version = 2;
      return sent.length === 1
        ? refused(409, "test_changed")
        : refused(422, "invalid_request", ["/questions/0/item"]);
    },
    () => held(version),
  );
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  (await shownButton(page, words.useVersion(2))).click();
  await expect.poll(() => page.textContent).toContain(words.laterVersion(2, 1));

  buttonOf(page, assembly.submitRevision(2)).click();
  await expect
    .poll(() => page.textContent)
    .toContain(words.refusals.test_changed);
  expect(page.textContent).not.toContain(DETAIL);
  (await shownButton(page, assembly.submitRevision(3))).click();
  await expect.poll(() => page.textContent).toContain(words.notTaken("Mars"));
  expect(page.textContent).not.toContain(DETAIL);
  const questions = [{ place: "I1", item: "itm_mars", version: 2 }];
  expect(sent).toEqual([
    { version: 1, questions },
    { version: 2, questions },
  ]);
});

test("what a colleague has put in the place meanwhile is exchanged no more", async () => {
  const sent: unknown[] = [];
  const page = showExchange(
    (body) => {
      sent.push(body);
      return refused(409, "test_changed");
    },
    () => (sent.length === 0 ? held(1) : held(2, 2)),
  );
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  (await shownButton(page, words.useVersion(2))).click();
  await expect.poll(() => page.textContent).toContain(words.count(1));
  buttonOf(page, assembly.submitRevision(2)).click();

  await expect.poll(() => page.textContent).toContain(words.count(0));
  expect(page.textContent).toContain(words.refusals.test_changed);
  expect(page.textContent).not.toContain(words.laterVersion(2, 2));
  buttonOf(page, assembly.submitRevision(3)).click();
  await expect.poll(() => page.textContent).toContain(words.none);
  expect(sent).toHaveLength(1);
});
