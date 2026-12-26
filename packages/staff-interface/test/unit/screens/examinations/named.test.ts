import { expect, test } from "vitest";

import { partsOf } from "../../../../src/screens/examinations/named.ts";

import PLATFORM from "../../../../../../docs/platform-api/openapi.json" with { type: "json" };

const { AddEntries, AdmitEvery, ReleaseResults } = PLATFORM.components.schemas;

test.for([
  ["added", AddEntries.properties.candidate_records.maxItems],
  ["admitted", AdmitEvery.properties.entries.maxItems],
  ["released", ReleaseResults.properties.entries.maxItems],
] as const)(
  "those to be %s are named once each, in order, as many in a request as the API takes",
  ([, most]) => {
    const entries = Array.from({ length: 2 * most + 1 }, (_, index) => index);
    const parts = partsOf(entries);
    expect(parts.map(({ length }) => length)).toEqual([most, most, 1]);
    expect(parts.flat()).toEqual(entries);
  },
);
