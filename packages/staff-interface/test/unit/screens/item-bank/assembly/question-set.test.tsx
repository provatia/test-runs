/** Making and changing a question set, and placing one in a test. */
import type { ListedContent } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ReadsOfScreen } from "../../../../../src/api/reads.tsx";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../src/locales/text-editor/english.ts";
import {
  ChangedQuestionSet,
  NewQuestionSet,
} from "../../../../../src/screens/item-bank/assembly/question-set.tsx";
import {
  ChangedTest,
  NewAssembly,
} from "../../../../../src/screens/item-bank/assembly/screens.tsx";
import { mathmlOf } from "../../../../../src/screens/item-bank/question/formula/convert.ts";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import { paste } from "../question/text/support.tsx";

const { assembly, questionSet: words } = ITEM_BANK;

/** A content object of the item bank. */
function listed(
  kind: "item" | "section",
  id: string,
  title: string,
): ListedContent {
  return {
    id,
    kind,
    title,
    qti_identifier: id,
    version: 1,
    created_at: "2026-12-05T09:00:00Z",
    ...(kind === "item" ? { topic: "Ratios" } : {}),
  };
}

test("a question of a set moved to a number is said to be there, and its button keeps the focus", async () => {
  const questions = Array.from({ length: 12 }, (_, index) =>
    listed("item", `itm_${String(index)}`, `Question ${String(12 - index)}`),
  );
  answerRequests((path) => ({
    data: path.includes("kind=item") ? questions : [],
  }));
  const { host } = showScreen(<NewQuestionSet />);
  press(await shownButton(host, assembly.addShown(12)));
  await userEvent.fill(
    page.getByRole("textbox", { name: words.title }),
    "Mars",
  );
  const name = assembly.moveItem(assembly.toNumber, "Question 3");
  await userEvent.click(await shownButton(host, name));
  await userEvent.fill(host.querySelector("[name=number]") ?? host, "1");
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(() => host.textContent)
    .toContain(assembly.movedToSection("Question 3", 1, "Mars"));
  expect(document.activeElement).toBe(buttonOf(host, name));
});

test("a question set added to a test leaves the focus at the button that adds another, or where the author has gone meanwhile", async () => {
  let read = heldAnswer();
  answerRequests((path) =>
    path.startsWith("/v1/question-sets/")
      ? read.answer
      : {
          data: path.includes("kind=section")
            ? ["Ratios", "Essays"].map((title) =>
                listed("section", `sec_${title}`, title),
              )
            : [],
        },
  );
  const { host } = showScreen(<NewAssembly />);
  /** Adds the set `title`, which is read once `meanwhile` is done. */
  const addSet = async (title: string, meanwhile: () => void) => {
    read = heldAnswer();
    await userEvent.click(buttonOf(host, words.add));
    await userEvent.click(await shownButton(host, assembly.addItem(title)));
    meanwhile();
    await read.give({
      id: `sec_${title}`,
      version: 1,
      question_set: { title, items: [], shuffle: false },
    });
    return shownButton(host, words.add);
  };
  const addsAnother = await addSet("Ratios", () => undefined);
  expect(document.activeElement).toBe(addsAnother);
  const title = host.querySelector<HTMLElement>("[name=title]");
  await addSet("Essays", () => title?.focus());
  expect(document.activeElement).toBe(title);
});

/** platform/staff-interface/questions#Instructions with a formula that cannot be read */
test("a question set is not sent while its instructions hold a formula that cannot be read", async () => {
  const sent: string[] = [];
  answerRequests((path) => {
    sent.push(path);
    return { data: [] };
  });
  const { host } = showScreen(<NewQuestionSet />);
  await userEvent.fill(
    page.getByRole("textbox", { name: words.title }),
    "Mars",
  );
  await userEvent.click(page.getByText(assembly.itemSettings, { exact: true }));
  const instructions = page.getByRole("textbox", {
    name: assembly.instructions,
  });
  await expect.element(instructions).toBeVisible();
  paste(
    instructions.element() as HTMLElement,
    `<p>${mathmlOf(String.raw`\unknown`)}</p>`,
  );
  await drawn();
  buttonOf(host, words.save).click();
  await expect
    .poll(() => host.textContent)
    .toContain(assembly.rules.instructions);
  expect(host.textContent).toContain(TEXT_EDITOR.unreadFormula);
  expect(sent).not.toContain("/v1/question-sets");
});

test("a refused question set shows each reason at what it is of, and keeps what was entered", async () => {
  let sent: unknown;
  answerRequests((path, body) => {
    if (path === "/v1/question-sets") {
      sent = JSON.parse(body ?? "");
      return refused(422, "invalid_request", [
        "/title",
        "/instructions",
        "/select",
        "/items",
        "/items/1",
      ]);
    }
    return {
      data: path.startsWith("/v1/content?kind=item")
        ? [listed("item", "itm_1", "Mars"), listed("item", "itm_2", "Venus")]
        : [],
    };
  });
  const { host } = showScreen(<NewQuestionSet />);
  await expect.poll(() => host.textContent).toContain(assembly.addShown(2));
  buttonOf(host, assembly.addShown(2)).click();
  await expect
    .poll(() => host.textContent)
    .toContain(assembly.itemsHeld(2, undefined));
  const field = host.querySelector<HTMLInputElement>("[name=select-set]");
  await userEvent.click(
    [...host.querySelectorAll("summary")].find((summary) =>
      summary.textContent.startsWith(assembly.itemSettings),
    ) ?? host,
  );
  await userEvent.fill(field ?? host, "3");
  buttonOf(host, words.save).click();
  await expect
    .poll(() =>
      [...host.querySelectorAll(".provatia-field-error")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([assembly.rules.title, assembly.rules.item, words.rules.select]);
  expect(host.textContent).toContain(assembly.rules.instructions);
  expect(host.textContent).toContain(words.rules.items);
  expect(sent).toEqual({
    title: "",
    // The newest is listed first, and asked last.
    items: [{ item: "itm_2" }, { item: "itm_1" }],
    select: 3,
  });
  expect(field?.value).toBe("3");
});

test("a set takes the place of the empty section of a new test, its questions count, and a section of a package is refused", async () => {
  let sent: unknown;
  let refusedAt = "/parts/0/sections/0/question_set";
  answerRequests((path, body) => {
    const id = path.split("/")[3];
    if (path === "/v1/tests") {
      sent = JSON.parse(body ?? "");
      return refused(422, "invalid_request", [refusedAt]);
    }
    if (path.startsWith("/v1/question-sets/")) {
      return id === "sec_old"
        ? refused(409, "not_a_question_set")
        : {
            id,
            qti_identifier: "ratios",
            version: 1,
            question_set: {
              title: "Ratios",
              // The newest is listed first, and asked last.
              items: [{ item: "itm_2" }, { item: "itm_1" }],
              select: 1,
              shuffle: true,
            },
          };
    }
    if (path === "/v1/content?ids=itm_2,itm_1") {
      return {
        data: [
          listed("item", "itm_1", "Mars"),
          listed("item", "itm_2", "Venus"),
        ],
      };
    }
    return {
      data: path.startsWith("/v1/content?kind=section")
        ? [
            listed("section", "sec_old", "Old"),
            listed("section", "sec_1", "Ratios of numbers"),
          ]
        : [],
    };
  });
  const { host } = showScreen(<NewAssembly />);
  buttonOf(host, words.add).click();
  await expect.poll(() => host.textContent).toContain("Ratios of numbers");
  buttonOf(host, assembly.addItem("Old")).click();
  await expect.poll(() => host.textContent).toContain(words.isImported("Old"));
  buttonOf(host, assembly.addItem("Ratios of numbers")).click();
  await expect
    .poll(() => host.textContent)
    .toContain(
      "Question set \u00b7 2 questions \u00b7 1 of 2 questions, shuffled",
    );
  await expect.poll(() => host.textContent).toContain(assembly.summary(1, 2));
  await expect
    .poll(() => host.textContent)
    .toContain(assembly.ofTopic("Ratios", 2));
  expect(host.querySelector("[name=section-0]")).toBeNull();

  const refusal = () =>
    host.querySelector(".provatia-field-error")?.textContent;
  buttonOf(host, assembly.submitNew).click();
  await expect.poll(refusal).toBe(words.rules.withoutMaximum);
  expect(sent).toHaveProperty("parts.0.sections", [{ question_set: "sec_1" }]);
  await userEvent.click(
    [...host.querySelectorAll("summary")].find((summary) =>
      summary.textContent.startsWith(assembly.testSettings),
    ) ?? host,
  );
  await userEvent.click(
    page.getByRole("radio", { name: assembly.scoreScales.points.label }),
  );
  // A set gone from the item bank is refused at the section itself.
  for (const field of [refusedAt, "/parts/0/sections/0"]) {
    refusedAt = "/title";
    buttonOf(host, assembly.submitNew).click();
    await expect.poll(refusal).toBe(assembly.rules.settings["/title"]);
    refusedAt = field;
    buttonOf(host, assembly.submitNew).click();
    await expect.poll(refusal).toBe(words.rules.placed);
  }
  buttonOf(host, assembly.removeItem("Ratios of numbers")).click();
  await expect.poll(() => host.textContent).toContain(assembly.summary(1, 0));
});

test("a test that keeps an earlier version of a set counts the questions of that version", async () => {
  answerRequests((path) => {
    const isFirst = path.endsWith("?version=1");
    const items = isFirst ? ["itm_1", "itm_2"] : ["itm_1"];
    if (path.startsWith("/v1/question-sets/")) {
      return {
        id: "sec_1",
        qti_identifier: "ratios",
        version: isFirst ? 1 : 2,
        question_set: {
          title: "Ratios",
          items: items.map((item) => ({ item })),
          shuffle: false,
        },
      };
    }
    return {
      data: path.startsWith("/v1/content?kind=section")
        ? [{ ...listed("section", "sec_1", "Ratios"), version: 2 }]
        : [],
    };
  });
  const { host } = showScreen(<NewAssembly />);
  buttonOf(host, words.add).click();
  await expect.poll(() => host.textContent).toContain("Ratios");
  buttonOf(host, assembly.addItem("Ratios")).click();
  await expect.poll(() => host.textContent).toContain(assembly.summary(1, 1));
  await page
    .getByLabelText(assembly.versionOf("Ratios"))
    .selectOptions(assembly.version(1));
  await expect.poll(() => host.textContent).toContain(assembly.summary(1, 2));
});

/** platform/staff-interface/loading#Slow or lost connection */
test("a test whose question set is not read says why, and counts nothing until it is", async () => {
  let isBusy = true;
  answerRequests((path) => {
    if (path === "/v1/tests/tst_1/assembly") {
      return {
        version: 1,
        assembly: {
          title: "Mars",
          navigation_mode: "nonlinear",
          explanations_shown: "after_test",
          score_scale: "points",
          parts: [{ title: "Ratios", sections: [{ question_set: "sec_1" }] }],
        },
      };
    }
    if (path === "/v1/question-sets/sec_1") {
      return isBusy
        ? refused(503, "temporarily_unavailable")
        : {
            id: "sec_1",
            version: 1,
            question_set: {
              title: "Ratios",
              items: [{ item: "itm_1" }],
              shuffle: false,
            },
          };
    }
    const kind = path.endsWith("sec_1") ? "section" : "item";
    return {
      data: [listed(kind, path.replace(/.*=/, ""), "Ratios of numbers")],
    };
  });
  const { host } = showScreen(
    <>
      <ChangedTest id="tst_1" />
      <ReadsOfScreen />
    </>,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.temporarily_unavailable);
  expect(host.textContent).not.toContain(assembly.summary(1, 0));
  expect(host.textContent).not.toContain(assembly.noTopics);
  isBusy = false;
  press(buttonOf(host, ENGLISH.retry));
  await expect.poll(() => host.textContent).toContain(assembly.summary(1, 1));
  await expect
    .poll(() => host.textContent)
    .toContain(assembly.ofTopic("Ratios", 1));
});

/** platform/staff-interface/actions#Change returned to after a colleague's */
test.for<[string, (id: string) => ReactNode]>([
  ["a test", (id) => <ChangedTest id={id} />],
  ["a question set", (id) => <ChangedQuestionSet id={id} />],
])(
  "a change of %s is shown for no other, and returned to says the version it was begun from, by which the page of what is saved knows a colleague's",
  async ([, screen]) => {
    let version = 1;
    answerRequests((path, body) => {
      if (body !== undefined) {
        return Response.json({ id: "saved", version: 3 }, { status: 201 });
      }
      return path.startsWith("/v1/tests/")
        ? {
            version,
            qti_identifier: "mars",
            assembly: {
              title: "Mars",
              navigation_mode: "nonlinear",
              explanations_shown: "after_test",
              score_scale: "points",
              parts: [],
            },
          }
        : path.startsWith("/v1/question-sets/")
          ? {
              version,
              question_set: { title: "Mars", items: [], shuffle: false },
            }
          : { data: [] };
    });
    const show = (content: ReactNode) => <Toasts>{content}</Toasts>;
    const shown = showScreen(show(screen("one")));
    const { host } = shown;
    const title = () =>
      host.querySelector<HTMLInputElement>("input[name=title]");
    await expect.poll(title).not.toBeNull();
    await userEvent.fill(title() ?? host, "Moons");
    await drawn();
    shown.show(show(null));
    shown.show(show(screen("another")));
    await expect.poll(() => title()?.value).toBe("Mars");
    shown.show(show(null));

    version = 2;
    shown.show(show(screen("one")));
    await expect.poll(() => title()?.value).toBe("Moons");
    expect(host.textContent).toContain(assembly.revisePurpose(1));
    buttonOf(host, assembly.submitRevision(3)).click();
    await expect
      .poll(() => window.location.pathname + window.location.search)
      .toBe("/item-bank/saved?changed=1");
  },
);
