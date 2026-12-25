import { expect, test } from "vitest";

import { repositoryFiles } from "../lib/workspace.ts";

test("the archive of each npm package holds what its build writes", () => {
  const without = repositoryFiles(/^packages\/[^/]+\/package\.json$/).filter(
    // Without `files`, `pnpm pack` takes the tests, and leaves out what git
    // ignores: the build.
    ({ text }) =>
      !(JSON.parse(text) as { files?: string[] }).files?.includes("dist"),
  );
  expect(without.map(({ path }) => path)).toEqual([]);
});
