import { expect, test } from "vitest";

import { largestItems } from "../lib/largest-documents.ts";

test("a package may hold each of the largest documents", () => {
  for (const document of largestItems(false)) {
    expect(Buffer.byteLength(document)).toBeLessThanOrEqual(2 * 1024 * 1024);
  }
});
