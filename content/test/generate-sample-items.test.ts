import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

import { sampleCopies } from "../generate-sample-items.ts";

test("the sample's manifest names the item of each of its 21 fixtures", () => {
  const items = sampleCopies().filter(({ copy }) => copy.endsWith("/item.xml"));
  expect(items).toHaveLength(21);
});

test.each(sampleCopies())(
  "the sample's $copy holds the bytes of the fixture's $fixture",
  ({ copy, fixture }) => {
    const copied = readFileSync(new URL(`../sample/${copy}`, import.meta.url));
    const original = readFileSync(
      new URL(
        `../../conformance/fixtures/rendering/${fixture}`,
        import.meta.url,
      ),
    );
    expect(copied.equals(original)).toBe(true);
  },
);
