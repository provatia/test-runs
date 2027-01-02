/** Exchanging questions of a test that has no assembly. */
import type { ListedContent, QuestionsOfTest } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ChangedTest } from "../../../../src/screens/item-bank/assembly/screens.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const { answers, assembly, exchange: words } = ITEM_BANK;

/** What each item gives that shows it, for the whole and for one answer. */
const POINTS: Readonly<
  Record<string, Pick<ListedContent, "points" | "answer_points">>
> = {
  itm_mars: { points: 1, answer_points: [{ least: 0, most: 1 }] },
  itm_earth: { points: 1, answer_points: [{ least: 0, most: 1 }] },
  itm_saturn: { points: 2.5, answer_points: [{ least: 0, most: 2.5 }] },
};

/** The content object `id` in version `version`. */
function listed(
  id: string,
  title: string,
  version = 1,
  points = POINTS[id],
): ListedContent {
  return {
    id,
    kind: id.startsWith("tst") ? "test" : "item",
    title,
    qti_identifier: id,
    version,
    created_at: "2026-12-05T09:00:00Z",
    ...(id.startsWith("tst") ? {} : { question_kinds: ["choice"], ...points }),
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
    superseded_content: [],
    parts: [
      {
        identifier: "P",
        title: "Planets, Moons",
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
                answer_points: [{ least: 0, most: 1 }],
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

/**
 * Shows the exchange of the questions of a test, whose saving `onSaved`
 * answers, given what is sent. The bank has a second version of "Mars",
 * `later`, which it does not tell of while `isBusy` holds.
 */
function showExchange(
  onSaved: (body: unknown) => unknown,
  stored: () => QuestionsOfTest = () => held(1),
  later = listed("itm_mars", "Mars", 2),
  isBusy = () => false,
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
      if (isBusy()) {
        return refused(503, "temporarily_unavailable");
      }
      return { data: path.endsWith("itm_mars") ? [later] : [] };
    }
    return path.startsWith("/v1/content?")
      ? {
          data: [
            listed("itm_earth", "Earth"),
            {
              ...listed("itm_neptune", "Neptune"),
              points: 1,
              answer_points: [{ least: -1, most: 1 }],
            },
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

/** platform/staff-interface/tests#Question whose wrong answers cost a point */
test("a question of the same points whose wrong answers cost some says what they must give, and is not offered", async () => {
  const page = showExchange(() => undefined);
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  await shownButton(page, words.useTitle("Earth"));
  expectNotOffered(
    page,
    "Neptune",
    `${words.points(1)} \u00b7 ${answers.mustGive(0, 1)}`,
  );
});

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

test("the dialog of a question whose later version is not read says why, and offers it once it is asked for again", async () => {
  let isBusy = true;
  const page = showExchange(
    () => undefined,
    undefined,
    undefined,
    () => isBusy,
  );
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  await expect
    .poll(() => page.querySelector("dialog")?.textContent)
    .toContain(ENGLISH.problems.temporarily_unavailable);
  isBusy = false;
  buttonOf(page, ENGLISH.retry).click();
  await shownButton(page, words.useVersion(2));
});

test("the questions of a test part stand under its title where that says more than those of its sections", async () => {
  const stored = held(1);
  const { parts } = stored;
  const [part] = parts;
  const [planets, moons] = part?.sections ?? [];
  if (part === undefined || planets === undefined || moons === undefined) {
    throw new Error("the test holds two sections");
  }
  const page = showExchange(
    () => undefined,
    () => ({
      ...stored,
      parts: [
        { identifier: "P1", title: "Planets", sections: [planets] },
        { identifier: "P2", title: "Afternoon", sections: [moons] },
      ],
    }),
  );
  await shownButton(page, words.exchangeTitle("Mars"));
  expect(
    [...page.querySelectorAll("section:has(ol) :is(h2, h3)")].map(
      ({ localName, textContent }) => `${localName} ${textContent}`,
    ),
  ).toEqual(["h2 Planets", "h2 Afternoon", "h3 Moons"]);
});

test("a place named as what every object has is exchanged once its question is", async () => {
  const [part] = held(1).parts;
  const [section] = part?.sections ?? [];
  const [mars] = section?.questions ?? [];
  if (part === undefined || section === undefined || mars === undefined) {
    throw new Error("the test holds a question");
  }
  const questions = [{ ...mars, place: "constructor" }];
  const stored = {
    ...held(1),
    parts: [{ ...part, sections: [{ ...section, questions }] }],
  };
  let sent: unknown;
  const page = showExchange(
    (body) => {
      sent = body;
      return refused(422, "invalid_request", ["/questions/0/item"]);
    },
    () => stored,
  );
  const exchange = await shownButton(page, words.exchangeTitle("Mars"));
  expect(page.textContent).toContain(words.count(0));
  exchange.click();
  (await shownButton(page, words.useTitle("Earth"))).click();
  await expect.poll(() => page.textContent).toContain(words.count(1));
  buttonOf(page, assembly.submitRevision(2)).click();
  await expect.poll(() => page.textContent).toContain(words.notTaken("Earth"));
  expect(sent).toEqual({
    version: 1,
    questions: [{ place: "constructor", item: "itm_earth", version: 1 }],
  });
});

test("a question takes the place of one that states no points, and those of a question set stay", async () => {
  const page = showExchange(() => undefined);
  (await shownButton(page, words.exchangeTitle("Venus"))).click();
  (await shownButton(page, words.useTitle("Saturn"))).click();
  await expect.poll(() => page.textContent).toContain(words.notCompared);
  expect(page.textContent).toContain(words.ofQuestionSet);
  expect(() => buttonOf(page, words.exchangeTitle("Moon"))).toThrow();
});

test("a question whose answers give what is not known says so, and takes the place as one that was not compared", async () => {
  const page = showExchange(
    () => undefined,
    () => held(1),
    listed("itm_mars", "Mars", 2, { points: 1 }),
  );
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  const later = await shownButton(page, words.useVersion(2));
  expect(page.querySelector("dialog")?.textContent).toContain(
    `${words.points(1)} \u00b7 ${answers.areUnknown}`,
  );
  later.click();
  await expect.poll(() => page.textContent).toContain(words.notCompared);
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

/** platform/staff-interface/tests#Question of an imported test put back */
test.each([
  ["an earlier one again says which", { restored_version: 1 }],
  ["none of the earlier says nothing of them", {}],
])("the later version of a question that is %s", async (_, again) => {
  const later = {
    id: "itm_mars",
    kind: "item" as const,
    title: "Mars",
    version: 2,
    latest_version: 3,
    ...again,
  };
  const page = showExchange(
    () => undefined,
    () => ({ ...held(1, 2), superseded_content: [later] }),
    listed("itm_mars", "Mars", 3),
  );
  (await shownButton(page, words.exchangeTitle("Mars"))).click();
  await shownButton(page, words.useVersion(3));
  const said = page.querySelector("dialog")?.textContent;
  expect(said?.includes(words.isAgain(3, 1))).toBe("restored_version" in again);
});

/** platform/staff-interface/tests#Corrected passage of an imported test */
test("a corrected passage is named, and saved without a question exchanged", async () => {
  const sent: unknown[] = [];
  const page = showExchange(
    (body) => {
      sent.push(body);
      return { version: 2 };
    },
    () => ({
      ...held(1),
      superseded_content: [
        {
          id: "stm_1",
          kind: "stimulus",
          title: "Rings of Saturn",
          version: 1,
          latest_version: 2,
        },
        {
          id: "itm_mars",
          kind: "item",
          title: "Mars",
          version: 1,
          latest_version: 2,
        },
      ],
    }),
  );
  await expect
    .poll(() => page.textContent)
    .toContain(`${words.takesPassages(1)}: Rings of Saturn`);
  buttonOf(page, assembly.submitRevision(2)).click();
  await expect.poll(() => sent).toEqual([{ version: 1, questions: [] }]);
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
  // In the words of the interface alone, without those of the API.
  const alert = () => page.querySelector("[role=alert]")?.textContent;
  await expect.poll(alert).toBe(words.refusals.test_changed);
  (await shownButton(page, assembly.submitRevision(3))).click();
  await expect
    .poll(alert)
    .toBe(`${ENGLISH.problems.invalid_request}${words.notTaken("Mars")}`);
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
