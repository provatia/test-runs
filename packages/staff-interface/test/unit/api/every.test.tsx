/** A list read whole, a page after another. */
import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { useEvery } from "../../../src/api/lists.ts";
import { answerRequests, buttonOf, drawn, showScreen } from "../../support.tsx";

/** What is read of the list `/v1/things`. */
function Things(): ReactNode {
  const { entries, isRead, refusal, retry } = useEvery<string>("/v1/things");
  return (
    <>
      <output>
        {entries.join(" ")} {isRead ? "whole" : "part"}
        {refusal === undefined ? "" : " refused"}
      </output>
      <button onClick={retry}>Again</button>
    </>
  );
}

/** platform/staff-interface/loading#List read in part */
test("a list whose second page was refused is no whole list once it is read again, until it is", async () => {
  const pages: ((answer: unknown) => void)[] = [];
  answerRequests(
    () =>
      new Promise((resolve) => {
        pages.push(resolve);
      }),
  );
  const { host } = showScreen(<Things />);
  const shown = () => host.querySelector("output")?.textContent;
  const answer = async (given: unknown) => {
    await expect.poll(() => pages.length).toBeGreaterThan(0);
    pages.shift()?.(given);
    await drawn();
  };
  const busy = () => new Response(null, { status: 503 });
  await answer({ data: ["a", "b"], next_cursor: "2" });
  await answer(busy());
  await expect.poll(shown).toBe("a b part refused");

  buttonOf(host, "Again").click();
  await drawn();
  expect(shown()).toBe("a b part");
  await answer({ data: ["a"], next_cursor: "2" });
  // The entries read before stay while the list is read again.
  expect(shown()).toBe("a b part");
  await answer(busy());
  await expect.poll(shown).toBe("a b part refused");

  buttonOf(host, "Again").click();
  await answer({ data: ["a", "b"], next_cursor: "2" });
  await answer({ data: ["c"] });
  await expect.poll(shown).toBe("a b c whole");
});
