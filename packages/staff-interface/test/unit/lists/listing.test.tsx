import { expect, test } from "vitest";

import type { Pages } from "../../../src/api/loading.ts";
import { Listing } from "../../../src/lists/listing.tsx";
import { showScreen } from "../../support.tsx";

/** The page `number` of a list, whose rows are gone. */
function emptied(number: number): Pages<string> {
  return {
    rows: [],
    isOfEarlierList: false,
    refusal: undefined,
    reload: () => undefined,
    number,
    hasOthers: number > 1,
    onPrevious: undefined,
    onNext: undefined,
  };
}

/** What the page `number` of a list without rows shows. */
function shown(number: number): string {
  const { host } = showScreen(
    <Listing
      label="Members"
      pages={emptied(number)}
      rowKey={(row) => row}
      emptyText="Nobody is here."
    >
      {(row) => row}
    </Listing>,
  );
  return host.textContent;
}

test("a list is said to be empty, and not for a later page whose last row was removed", () => {
  expect(shown(1)).toContain("Nobody is here.");
  expect(shown(2)).toContain("Page 2");
  expect(shown(2)).not.toContain("Nobody is here.");
});
