/** Finding questions by their words, their kind, and their topic. */
import type { ListedContent } from "@provatia/platform-client";
import { beforeAll, expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ReadsOfScreen } from "../../../../src/api/reads.tsx";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { navigate } from "../../../../src/navigation/routing.tsx";
import { NewAssembly } from "../../../../src/screens/item-bank/assembly/screens.tsx";
import { ContentScreen } from "../../../../src/screens/item-bank/content.tsx";
import { ItemBank } from "../../../../src/screens/item-bank/list.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  notEditable,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const { content: words } = ENGLISH;

/** A question titled `title`, of the kinds and the topic given. */
function question(
  title: string,
  about: Pick<ListedContent, "question_kinds" | "topic">,
): ListedContent {
  return {
    id: `itm_${title.toLowerCase()}`,
    kind: "item",
    qti_identifier: title,
    title,
    version: 1,
    created_at: "2026-12-05T09:00:00Z",
    ...about,
  };
}

const QUESTIONS = [
  question("Mars", { question_kinds: ["choice"], topic: "Planets" }),
  question("Moons", { question_kinds: ["typed", "essay"], topic: "Planets" }),
  question("Speed", { question_kinds: ["choice"] }),
];

/** The content that the item bank lists at `path`, of `QUESTIONS`. */
function listed(path: string): unknown {
  const { pathname, searchParams: sought } = new URL(path, "http://staff");
  if (pathname === "/v1/topics") {
    return { data: [{ topic: "Planets" }] };
  }
  return pathname !== "/v1/content"
    ? { data: [] }
    : {
        data: QUESTIONS.filter(
          ({ kind, title, topic, question_kinds: kinds = [] }) =>
            kind === sought.get("kind") &&
            title.includes(sought.get("title") ?? "") &&
            topic === (sought.get("topic") ?? topic) &&
            kinds.some(
              (each) => each === (sought.get("question_kind") ?? each),
            ),
        ),
      };
}

/** The field of `host` labelled `label`, once it is there. */
async function fieldOf(
  host: HTMLElement,
  label: string,
): Promise<HTMLInputElement> {
  const labelled = () =>
    [...host.querySelectorAll("label")].find(
      ({ textContent }) => textContent === label,
    )?.control;
  await expect.poll(labelled).toBeTruthy();
  return labelled() as HTMLInputElement;
}

/** The rows of `host`, each with its title and what is known of it. */
function rowsOf(
  host: HTMLElement,
  rows = ".provatia-row",
): readonly (readonly string[])[] {
  return [...host.querySelectorAll(rows)].map((row) => [
    row.querySelector(".provatia-row-title")?.textContent ?? "",
    row.querySelector(".provatia-row-note")?.textContent ?? "",
  ]);
}

beforeAll(async () => {
  // The preview's code arrives here, and no test waits for it.
  await import("../../../../src/screens/item-bank/preview.tsx");
});

test("the item bank shows the kinds and the topic of each question, and narrows them by words, topic, and kind together", async () => {
  const requests = answerRequests(listed);
  const { host } = showScreen(<ItemBank />);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      ["Mars", "Multiple choice \u00b7 Planets"],
      ["Moons", "Typed answer, essay \u00b7 Planets"],
      ["Speed", "Multiple choice"],
    ]);
  // Each of the four lists of the screen is read by one request.
  expect(requests().toSorted()).toEqual([
    "/v1/content?kind=item",
    "/v1/content?kind=section",
    "/v1/content?kind=stimulus",
    "/v1/content?kind=test",
    "/v1/topics",
  ]);
  await userEvent.selectOptions(await fieldOf(host, words.topic), "Planets");
  await expect
    .poll(() => rowsOf(host).map(([title]) => title))
    .toEqual(["Mars", "Moons"]);
  await userEvent.selectOptions(
    await fieldOf(host, words.questionKind),
    words.questionKinds.essay,
  );
  await expect
    .poll(() => rowsOf(host).map(([title]) => title))
    .toEqual(["Moons"]);
  const before = requests().length;
  await userEvent.fill(await fieldOf(host, words.titleContains), "Mars");
  await expect.poll(() => host.textContent).toContain(words.noneFound);
  // Nothing but a question has a topic or a kind of question.
  expect(requests().slice(before)).toEqual([
    "/v1/content?kind=item&title=Mars&topic=Planets&question_kind=essay",
  ]);
});

test("the topics to choose from stand by their names, a number in one by its value", async () => {
  answerRequests((path) =>
    path === "/v1/topics"
      ? {
          data: ["Chapter 10", "Chapter 2", "algebra"].map((topic) => ({
            topic,
          })),
        }
      : listed(path),
  );
  const { host } = showScreen(<ItemBank />);
  const field = await fieldOf(host, words.topic);
  expect(
    [...field.querySelectorAll("option")].map(({ textContent }) => textContent),
  ).toEqual([words.everyTopic, "algebra", "Chapter 2", "Chapter 10"]);
});

test("a topic is not offered while no question has one", async () => {
  answerRequests((path) =>
    path === "/v1/topics" ? { data: [] } : listed(path),
  );
  const { host } = showScreen(<ItemBank />);
  await fieldOf(host, words.questionKind);
  expect(host.textContent).not.toContain(words.everyTopic);
});

/** platform/staff-interface/questions#Question previewed from the picker */
test("a question previewed from the picker leaves the test and the questions found as they were", async () => {
  let previewed: unknown;
  const requests = answerRequests((path, body) => {
    if (path === "/v1/previews") {
      previewed = JSON.parse(body ?? "");
      return refused(503, "kernel_unavailable");
    }
    return path.endsWith("/description")
      ? { title: "Speed", declares_context: true }
      : listed(path);
  });
  navigate("/item-bank/assembly");
  const { host } = showScreen(
    <main>
      <NewAssembly />
    </main>,
  );
  const { assembly, itemBank } = ITEM_BANK;
  const held = () =>
    [...host.querySelectorAll(".staff-entry-name")].map(
      ({ textContent }) => textContent,
    );
  await userEvent.selectOptions(
    await fieldOf(host, words.questionKind),
    words.questionKinds.choice,
  );
  const found = () => rowsOf(host, `ul[aria-label="${words.found}"] > *`);
  await expect.poll(found).toHaveLength(2);
  press(buttonOf(host, assembly.addItem("Mars")));
  await expect.poll(held).toEqual(["MarsMultiple choice \u00b7 Planets"]);
  const before = found();
  const asked = requests().length;

  const opener = buttonOf(host, itemBank.previewTitle("Speed"));
  opener.focus();
  press(opener);
  await expect
    .poll(() => document.querySelector("dialog")?.textContent)
    .toContain(ENGLISH.problems.kernel_unavailable);
  expect(previewed).toEqual({ item: "itm_speed", version: 1 });
  const heading = document.querySelector("dialog h2");
  expect(heading?.textContent).toBe(itemBank.previewTitle("Speed"));
  await shownButton(document.body, itemBank.previewOptions);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => document.querySelector("dialog")).toBeNull();

  expect(document.activeElement).toBe(opener);
  expect(held()).toEqual(["MarsMultiple choice \u00b7 Planets"]);
  expect(found()).toEqual(before);
  expect(requests().slice(asked).toSorted()).toEqual([
    "/v1/content/itm_speed/versions/1/description",
    "/v1/previews",
  ]);
});

test("the topic of a question is changed on its page, and taken away", async () => {
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (path === "/v1/content/itm_mars") {
      const mars = question("Mars", {});
      if (body === undefined) {
        return { ...mars, topic: "Planets" };
      }
      sent.push(JSON.parse(body));
      const { topic } = JSON.parse(body) as { topic: string | null };
      return { ...mars, ...(topic === null ? {} : { topic }) };
    }
    if (path.startsWith("/v1/questions/")) {
      return notEditable("the weight A1");
    }
    return path.endsWith("/description")
      ? {
          title: "Mars",
          companion_materials: [],
          question_kinds: ["choice"],
          outcomes: [],
          vendor_extensions: [],
        }
      : listed(path);
  });
  const { host } = showScreen(
    <ContentScreen id="itm_mars" scopes={["content:read", "content:write"]} />,
  );
  const lead = () => host.querySelector(".staff-lead")?.textContent;
  const field = await fieldOf(host, words.topic);
  expect(field.value).toBe("Planets");
  await userEvent.fill(field, " Red planets ");
  press(buttonOf(host, ENGLISH.save));
  await expect
    .poll(lead)
    .toContain("Multiple choice \u00b7 Red planets \u00b7 ");
  await userEvent.fill(await fieldOf(host, words.topic), " ");
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(lead).toContain("Multiple choice \u00b7 version 1");
  expect(sent).toEqual([{ topic: "Red planets" }, { topic: null }]);
  await drawn();
});

/** platform/staff-interface/loading#Topic chosen on a slow connection */
test("the questions found before a topic was chosen cannot be added while those of the topic are awaited", async () => {
  const { promise: held, resolve: answer } = Promise.withResolvers<undefined>();
  answerRequests((path) =>
    path.includes("topic=") ? held.then(() => listed(path)) : listed(path),
  );
  const { host } = showScreen(
    <>
      <NewAssembly />
      <ReadsOfScreen />
    </>,
  );
  const { assembly } = ITEM_BANK;
  const found = () => rowsOf(host, `ul[aria-label="${words.found}"] > *`);
  const add = () => buttonOf(host, assembly.addItem("Speed"));
  await expect.poll(() => found()).toHaveLength(3);
  await userEvent.selectOptions(await fieldOf(host, words.topic), "Planets");

  expect(found()).toHaveLength(3);
  add().focus();
  expect(document.activeElement).not.toBe(add());
  add().scrollIntoView({ block: "center" });
  const { x, y, width, height } = add().getBoundingClientRect();
  const pressed = document.elementFromPoint(x + width / 2, y + height / 2);
  expect(add().contains(pressed)).toBe(false);
  expect(buttonOf(host, assembly.addShown(3))).toHaveProperty("disabled", true);
  await expect
    .poll(() => host.textContent, { timeout: 3000 })
    .toContain(ENGLISH.fetching);

  answer(undefined);
  await expect.poll(() => found()).toHaveLength(2);
  await userEvent.click(buttonOf(host, assembly.addShown(2)));
  await expect
    .poll(() => host.textContent)
    .toContain(assembly.itemsHeld(2, undefined));
  expect(host.textContent).not.toContain(ENGLISH.fetching);
});

test("a search cleared after nothing was found stays where it was typed in, and says nothing of the item bank before it is read", async () => {
  const { promise: held, resolve: answer } = Promise.withResolvers<undefined>();
  let isHeld = false;
  answerRequests((path) =>
    isHeld ? held.then(() => listed(path)) : listed(path),
  );
  const { host } = showScreen(<ItemBank />);
  const field = await fieldOf(host, words.titleContains);
  await userEvent.fill(field, "Pluto");
  await expect
    .poll(() => host.textContent)
    .toContain(ITEM_BANK.itemBank.noMatch);
  isHeld = true;
  await userEvent.fill(field, "");
  await expect
    .poll(() => host.textContent)
    .not.toContain(ITEM_BANK.itemBank.noMatch);
  expect(document.activeElement).toBe(field);
  answer(undefined);
  await expect.poll(() => rowsOf(host)).toHaveLength(3);
  expect(document.activeElement).toBe(field);
});
