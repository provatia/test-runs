import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { usePagedRows } from "../../../src/api/lists.ts";
import { buttonOf, drawn, showScreen } from "../../support.tsx";

/** A page of a list of 200 rows, by its first row and its last. */
function Rows(): ReactNode {
  const { rows, number, onNext } = usePagedRows(
    "rows",
    Array.from({ length: 200 }, (_, index) => index + 1),
    { refusal: undefined, reload: () => undefined },
  );
  return (
    <>
      <output>
        {number}: {rows?.at(0)} to {rows?.at(-1)}
      </output>
      {onNext === undefined ? null : <button onClick={onNext}>Next</button>}
    </>
  );
}

test("a list that fills its last page has no page after it", async () => {
  const { host } = showScreen(<Rows />);
  expect(host.textContent).toBe("1: 1 to 100Next");
  buttonOf(host, "Next").click();
  await drawn();
  expect(host.textContent).toBe("2: 101 to 200");
});
