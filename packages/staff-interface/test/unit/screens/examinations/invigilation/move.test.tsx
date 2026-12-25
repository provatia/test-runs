import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { MoveEntryScreen } from "../../../../../src/screens/examinations/invigilation/move.tsx";
import { answerRequests, drawn, showScreen } from "../../../../support.tsx";

/** platform/staff-interface/examinations#Make-up examination of the same title */
test("the examinations a candidate may be moved to are told apart by when they open", async () => {
  answerRequests((path) =>
    path.includes("/entries/")
      ? { id: "ent_1", name: "Ani", candidate_record: "cnd_1", room: null }
      : {
          data: path.includes("draft")
            ? ["11", "18"].map((day) => ({
                id: `exm_${day}`,
                title: "Mars",
                opens_at: `2027-01-${day}T02:00:00Z`,
              }))
            : [],
        },
  );
  const { host } = showScreen(<MoveEntryScreen id="exm_1" entry="ent_1" />);
  const options = () =>
    [...host.querySelectorAll("option")].slice(1).map(({ text }) => text);
  await expect.poll(options).toHaveLength(2);
  expect(options()[0]).toMatch(/^Mars, 11 Jan 2027/);
  expect(options()[1]).toMatch(/^Mars, 18 Jan 2027/);
});

test("a move says that there is no other examination once every one is read", async () => {
  const words = EXAMINATIONS.moves;
  const held = Promise.withResolvers<Response>();
  const fetching = vi.spyOn(window, "fetch").mockImplementation((input) => {
    const url = input instanceof Request ? input.url : String(input);
    return url.includes("state=published")
      ? held.promise
      : Promise.resolve(
          Response.json(
            url.includes("state=draft")
              ? { data: [] }
              : { id: "ent_1", name: "Ani", candidate_record: "cnd_1" },
          ),
        );
  });
  onTestFinished(() => fetching.mockRestore());
  const { host } = showScreen(<MoveEntryScreen id="exm_1" entry="ent_1" />);
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  await drawn();
  expect(host.textContent).not.toContain(words.noneToMoveTo);
  held.resolve(Response.json({ data: [] }));
  await expect.poll(() => host.textContent).toContain(words.noneToMoveTo);
});
