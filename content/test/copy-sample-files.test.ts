import { existsSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

import { sampleCopies } from "../copy-sample-files.ts";

/** The directory of the rendering fixtures. */
const FIXTURES = new URL(
  "../../conformance/fixtures/rendering/",
  import.meta.url,
);

/** The text of the file `path` of the sample. */
function sample(path: string): string {
  return readFileSync(new URL(`../sample/${path}`, import.meta.url), "utf8");
}

test("each of the 21 questions of the sample stands at the path of its fixture, and the 16 that have an answer give a point each, of the test's 16", () => {
  const paths = [...sample("test.xml").matchAll(/href="items\/([^"]+)"/g)].map(
    ([, path = ""]) => path,
  );
  expect(paths).toHaveLength(21);
  for (const path of paths) {
    expect(existsSync(new URL(path, FIXTURES))).toBe(true);
  }
  const scored = paths.filter((path) =>
    /<qti-correct-response>.*normal-maximum="1".*<qti-response-processing /s.test(
      sample(`items/${path}`),
    ),
  );
  expect(scored).toHaveLength(16);
  expect(sample("test.xml")).toContain(
    'identifier="SCORE" cardinality="single" base-type="float" normal-maximum="16"',
  );
});

test.each(sampleCopies())(
  "the sample's $copy holds the bytes of the fixture's $fixture",
  ({ copy, fixture }) => {
    const copied = readFileSync(new URL(`../sample/${copy}`, import.meta.url));
    const original = readFileSync(new URL(fixture, FIXTURES));
    expect(copied.equals(original)).toBe(true);
  },
);
