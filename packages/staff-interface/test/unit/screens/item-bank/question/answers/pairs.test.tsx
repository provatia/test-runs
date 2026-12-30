/** The matches of pairs, as an author types them. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../../src/locales/question/english.ts";
import { contentPage, open, stored } from "../support.tsx";

/** platform/staff-interface/questions#Match of one pair of two that share it */
test("typing the match of one pair leaves that of another that shares it, and keeps the focus", async () => {
  contentPage(1, (path) =>
    path === "/v1/questions/itm_2"
      ? {
          ...stored(1),
          question: {
            kind: "statements",
            as_pairs: true,
            language: "en",
            text: "<p>Where does each lie?</p>",
            columns: [
              { id: "m1", text: "Asia", takes: 2 },
              { id: "m2", text: "Africa", takes: 1 },
            ],
            statements: [
              { id: "e1", text: "Indonesia", right: ["m1"] },
              { id: "e2", text: "Egypt", right: ["m2"] },
              { id: "e3", text: "Japan", right: ["m1"] },
            ],
            points: 1,
          },
        }
      : undefined,
  );
  const { textOf } = await open("/item-bank/itm_2/revision");
  const match = (number: number) => textOf(ENGLISH.matchOf(number));
  await expect.poll(() => match(3).textContent).toBe("Asia");
  const third = match(3);

  await userEvent.click(third);
  await userEvent.keyboard("{End}, east");

  expect(match(3).textContent).toBe("Asia, east");
  expect(match(1).textContent).toBe("Asia");
  expect(match(3)).toBe(third);
  expect(document.activeElement).toBe(third);
});
