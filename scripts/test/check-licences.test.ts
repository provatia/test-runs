import { expect, test } from "vitest";

import { boundaryFindings, licenseFindings } from "../check-licences.ts";

test.each([
  ["Apache-2.0", "Apache-2.0", "LICENSE", 0],
  ["Apache-2.0", "AGPL-3.0-only", "LICENSE", 1],
  ["Apache-2.0", "Apache-2.0", "nothing", 1],
  ["AGPL-3.0-only", "AGPL-3.0-only", "nothing", 0],
])(
  "a part under %s that depends on one under %s and on a crate of another repository, and holds %s, has %i faults",
  (license, dependencyLicense, held, count) => {
    const parts = [
      { name: "a", directory: "a", license, dependencies: ["b", "serde"] },
      {
        name: "b",
        directory: "b",
        license: dependencyLicense,
        dependencies: [],
      },
    ];
    expect(
      boundaryFindings(
        parts,
        (directory) => directory === "b" || held === "LICENSE",
      ),
    ).toHaveLength(count);
  },
);

test("a package whose licence the list lacks is found", () => {
  expect(
    licenseFindings(
      { MIT: [{ name: "a" }], "(MIT OR GPL-3.0)": [{ name: "b" }] },
      new Set(["MIT"]),
    ),
  ).toEqual([
    {
      place: "b",
      message: "(MIT OR GPL-3.0) is no licence of deny.toml's list",
    },
  ]);
});
