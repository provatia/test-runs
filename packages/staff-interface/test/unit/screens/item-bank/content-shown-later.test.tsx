import { expect, test, vi } from "vitest";

import { Link } from "../../../../src/navigation/routing.tsx";
import { ContentScreen } from "../../../../src/screens/item-bank/content.tsx";
import "../../../../src/screens/item-bank/index.tsx";
import { answerRequests, drawn, showScreen } from "../../../support.tsx";

const player = vi.hoisted(() => Promise.withResolvers<undefined>());

vi.mock(
  import("../../../../src/screens/item-bank/question/shown.tsx"),
  async (original) => {
    await player.promise;
    return original();
  },
);

/** platform/staff-interface/loading#Question read before the player */
test("a question's page stays, with its heading and what is done with it, while the code that shows the question loads", async () => {
  answerRequests((path) =>
    path.endsWith("/description")
      ? {
          title: "Red planet",
          question_kinds: [],
          outcomes: [],
          vendor_extensions: [],
          companion_materials: [],
        }
      : path.startsWith("/v1/questions/")
        ? {
            id: "itm_1",
            version: 1,
            root: "root_1",
            path: "red.xml",
            question: {
              kind: "one_answer",
              language: "en",
              title: "Red planet",
              text: "<p>Which planet is red?</p>",
              options: [
                { id: "A", text: "Venus" },
                { id: "B", text: "Mars" },
              ],
              right: "B",
              points: 1,
            },
          }
        : /\/(references|examinations|topics)/.test(path)
          ? { data: [] }
          : {
              id: "itm_1",
              kind: "item",
              title: "Red planet",
              qti_identifier: "red",
              version: 1,
              created_at: "2026-12-05T09:00:00Z",
            },
  );
  const { host } = showScreen(
    <ContentScreen id="itm_1" scopes={["content:read", "content:write"]} />,
  );
  const change = () =>
    host.querySelector('a[href="/item-bank/itm_1/revision"]');
  await expect.poll(change).not.toBeNull();
  await drawn();
  expect(change()?.checkVisibility()).toBe(true);
  expect(host.querySelector("h1")?.checkVisibility()).toBe(true);
  player.resolve(undefined);
  await expect.poll(() => host.querySelector("provatia-item")).not.toBeNull();
});

/** platform/staff-interface/loading#Area opened once its link is neared */
test("the code of a screen of the item bank begins to load as a link to it has the focus", async () => {
  const isAskedFor = () =>
    performance
      .getEntriesByType("resource")
      .some(({ name }) =>
        name.includes("/item-bank/assembly/question-set.tsx"),
      );
  const { host } = showScreen(
    <Link to="/item-bank/question-sets/new">New</Link>,
  );
  expect(isAskedFor()).toBe(false);
  host.querySelector("a")?.focus();
  await expect.poll(isAskedFor).toBe(true);
});
