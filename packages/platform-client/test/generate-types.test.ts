import { readFile } from "node:fs/promises";
import { expect, test } from "vitest";

import { generateTypes, TYPES_FILE } from "../scripts/generate-types.ts";

// platform/api-conventions#Endpoint added to the description
test("the committed types are generated from the committed OpenAPI description", async () => {
  expect(
    await readFile(TYPES_FILE, "utf8"),
    "src/openapi.ts differs from what scripts/generate-types.ts generates; regenerate it with: pnpm --filter @provatia/platform-client generate-types",
  ).toBe(await generateTypes());
});
